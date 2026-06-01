---
id: PLAYBOOK-7a5wn
title: Deploy Service
automation_level: l3
version: 2
prev_version: '1'
changelog: Promoted l2 → l3
capabilities: []
steps:
- name: Build
  command: docker build -t svc .
  requires: []
verification: []
rollback: []
created: 2026-05-30
updated: 2026-05-31
---

