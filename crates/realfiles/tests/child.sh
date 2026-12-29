#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
case $2 in
    */crash*) kill -SEGV $$ ;;
    */late-crash*) echo shown; kill -SEGV $$ ;;
    */hang*) exec tail -f /dev/null ;;
    */silent*) ;;
    */no-room*) exit 2 ;;
    *) printf 'shown\t5\t6\t70\t8\n' ;;
esac
