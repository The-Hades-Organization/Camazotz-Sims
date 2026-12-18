#!/usr/bin/env python3
"""Gera baseline.json: os documentos iniciais do dispositivo, um por caminho canônico.

Uso: python3 -I tools/make_baseline.py FIRST_R1.json FIRST_R2.json STORAGE_DIR > baseline.json

FIRST_R1/FIRST_R2: {caminho: corpo cru} com a primeira leitura bem-sucedida de cada caminho em cada execução
(antes das escritas de teste). STORAGE_DIR: o diretório de armazenamento do dispositivo antes da execução 1.
Serial, MAC e modelo ficam vazios: o simulador os preenche em tempo de execução (identidade fictícia e gravação).
"""
import json
import os
import sys
from collections import OrderedDict

r1 = json.load(open(sys.argv[1]))
r2 = json.load(open(sys.argv[2]))
sd = sys.argv[3]


def load(raw):
    return json.loads(raw, object_pairs_hook=OrderedDict)


def stored(rel):
    with open(os.path.join(sd, rel), encoding='utf-8') as f:
        return json.loads(f.read(), object_pairs_hook=OrderedDict)


out = OrderedDict()
dev = load(r1['/Device'])
dev['Serial'] = ''
dev['MacString'] = ''
dev['Model'] = ''
out['/Device'] = dev
for p in ['/GPS', '/BaseController', '/ControllerHealth', '/ControllerHealth/RetainFault', '/ModuleConfigs',
          '/Clock/Config', '/Network', '/Cabinet/Config', '/DetectorConfigs/Detectors',
          '/DetectorConfigs/GlobalConfig', '/CriticalConfig/SignalGroups', '/CriticalConfig/GreenConflictTable',
          '/CriticalConfig/SignalHeadFaultsByType', '/CriticalConfig/FaultIsolation',
          '/CriticalConfig/GroupFaultRecovery', '/CriticalConfig/GlobalSafetyParameters',
          '/CriticalConfig/StartupSequence', '/CriticalConfig/DetectorImportanceConfig']:
    out[p] = load(r1[p])
out['/Defines'] = load(r2['/Defines'])
out['/Cabinet/State'] = load(r2['/Cabinet'])['State']
out['/HealthCheckup'] = load(r2['/HealthCheckup'])
out['/DetectorData'] = load(r2['/DetectorData'])
out['/Clock/State'] = load(r1['/Clock/State'])
for i, sp in enumerate(load(r2['/CriticalConfig/SpecialDemands']), 1):
    out[f'/CriticalConfig/SpecialDemands/{i}'] = sp
vcs = load(r2['/VirtualControllers'])
for vc in vcs:
    n = vc['Id']
    for part in ['Config', 'State', 'Strategy', 'PlanForcing', 'EmergencyPlan']:
        out[f'/VirtualControllers/{n}/{part}'] = vc[part]
# VC1 Config/Strategy/PlanForcing/EmergencyPlan antes das escritas de teste (r1)
for part in ['Config', 'Strategy', 'PlanForcing', 'EmergencyPlan']:
    out[f'/VirtualControllers/1/{part}'] = load(r1[f'/VirtualControllers/1/{part}'])
for vc in range(1, 5):
    for kind, folder in [('TrafficPlans', 'tr'), ('PeriodicEvents', 'per'), ('ScheduleEvents', 'sch')]:
        d = os.path.join(sd, f'virtctr/{vc}/{folder}')
        if not os.path.isdir(d):
            continue
        for name in sorted(os.listdir(d), key=lambda x: int(x.split('.')[0])):
            out[f'/VirtualControllers/{vc}/{kind}/{name.split(".")[0]}'] = stored(f'virtctr/{vc}/{folder}/{name}')
for name in sorted(os.listdir(os.path.join(sd, 'detgrp')), key=lambda x: int(x.split('.')[0])):
    out[f'/DetectorGroups/{name.split(".")[0]}'] = stored(f'detgrp/{name}')
for name in sorted(os.listdir(os.path.join(sd, 'users'))):
    if name[0].isdigit():
        out[f'/Users/{name.split(".")[0]}'] = stored(f'users/{name}')
json.dump(out, sys.stdout, ensure_ascii=False, separators=(',', ':'))
