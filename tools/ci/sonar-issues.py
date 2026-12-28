#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
import json
import os
import sys
import urllib.request

HOST = "https://sonarcloud.io"
PAGE_SIZE = 500


def fetch(path):
    with urllib.request.urlopen(HOST + "/api/" + path, timeout=60) as response:
        return json.load(response)


def location(item):
    return "%s:%s" % (item["component"].split(":", 1)[-1], item.get("line", "-"))


def fetch_all(path, list_name):
    items = []
    page = 1
    while True:
        data = fetch("%s&ps=%d&p=%d" % (path, PAGE_SIZE, page))
        items.extend(data.get(list_name, []))
        paging = data.get("paging", {})
        total = paging.get("total", data.get("total", len(items)))
        if page * PAGE_SIZE >= total or not data.get(list_name):
            return items, total
        page += 1


def main():
    key = os.environ["SONAR_PROJECT_KEY"]
    scope = os.environ["SONAR_SCOPE"]
    issues, issue_count = fetch_all("issues/search?componentKeys=%s&%s&resolved=false" % (key, scope), "issues")
    hotspots, hotspot_count = fetch_all("hotspots/search?projectKey=%s&%s&status=TO_REVIEW" % (key, scope),
                                        "hotspots")
    for i in issues:
        print("ISSUE   %-8s %-18s %s  %s" % (i.get("severity", ""), i["rule"], location(i), i["message"]))
    for h in hotspots:
        print("HOTSPOT %-8s %-18s %s  %s" % (h.get("vulnerabilityProbability", ""), h.get("ruleKey", ""),
                                             location(h), h["message"]))
    print("%d open issues, %d hotspots to review" % (issue_count, hotspot_count))
    return 1 if issue_count or hotspot_count else 0


if __name__ == "__main__":
    sys.exit(main())
