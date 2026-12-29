# SPDX-License-Identifier: LGPL-2.1-or-later
import random
from pathlib import Path

from docx import Document
from openpyxl import Workbook
from openpyxl.styles import Font

OUT = Path(__file__).parent / "samples"
OUT.mkdir(exist_ok=True)

jetty = Document()
jetty.add_heading("Jetty renewal plan", 0)
jetty.add_paragraph("The jetty has carried the club for forty years. Three of its nine frames are soft below the waterline, and the deck boards no longer hold a screw.")
jetty.add_heading("Why now", 1)
p = jetty.add_paragraph("Renewing ")
p.add_run("the whole deck").bold = True
p.add_run(" costs about a third more than patching it, but it lasts thirty years instead of five.")
jetty.add_paragraph("Größe, naïve façade, œuvre, 12 €, emoji 🛶 and a long word: Donaudampfschifffahrtsgesellschaft.")
jetty.add_heading("Steps", 1)
for step in ["Order larch boards in January", "Lift the old deck in March", "Replace frames three, four and seven", "Lay the new deck before Easter"]:
    jetty.add_paragraph(step, style="List Number")
table = jetty.add_table(rows=1, cols=3)
table.style = "Table Grid"
for cell, name in zip(table.rows[0].cells, ["Part", "Count", "Cost"]):
    cell.text = name
for row in [("Boards", "120", "1 440"), ("Frames", "3", "900"), ("Screws", "1 000", "85")]:
    for cell, value in zip(table.add_row().cells, row):
        cell.text = value
jetty.add_heading("Who helps", 1)
for i in range(8):
    jetty.add_paragraph(f"Work day {i + 1}: meet at the shed at nine, bring gloves. Lunch is on the club, and whoever stays for the clearing up chooses the cake for the next time.")
jetty.save(OUT / "jetty.docx")

words = "water board frame season harbour member boat winter rope paint shed key list money spring storm quiet early repair order price week plan crew line tide lamp stone path house".split()
random.seed(7)
long = Document()
for chapter in range(60):
    long.add_heading(f"Chapter {chapter + 1}", 1)
    for _ in range(12):
        text = " ".join(random.choice(words) for _ in range(90))
        long.add_paragraph(text.capitalize() + ".")
long.save(OUT / "report-long.docx")

book = Workbook()
costs = book.active
costs.title = "Costs"
costs.append(["Item", "Count", "Price", "Total"])
for i, (name, count, price) in enumerate([("Boards", 120, 12), ("Frames", 3, 300), ("Screws", 1000, 0.085), ("Paint", 12, 23.5), ("Rope", 80, 1.9), ("Lamps", 6, 41), ("Skip hire", 1, 260), ("Food", 45, 6.5)], start=2):
    costs.append([name, count, price, f"=B{i}*C{i}"])
costs.append(["Sum", None, None, "=SUM(D2:D9)"])
for cell in costs[1]:
    cell.font = Font(bold=True)
for row in costs.iter_rows(min_row=2, min_col=3, max_col=4):
    for cell in row:
        cell.number_format = "0.00"
book.save(OUT / "budget.xlsx")
