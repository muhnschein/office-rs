import random, datetime
from docx import Document
from docx.shared import Pt, RGBColor, Cm
from openpyxl import Workbook
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
from openpyxl.chart import BarChart, LineChart, PieChart, Reference
from openpyxl.formatting.rule import DataBarRule, ColorScaleRule
from pptx import Presentation
from pptx.util import Inches, Pt as PPt
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE
from pptx.enum.shapes import MSO_SHAPE
from pptx.dml.color import RGBColor as PRGB
from PIL import Image, ImageDraw
random.seed(7)
W="harbour ferry island timetable archipelago passenger winter summer route terminal ticket crossing weather captain deck cargo vessel schedule northern coastal municipal budget report annual maintenance engine safety committee proposal".split()
def sent(n=14): return " ".join(random.choice(W) for _ in range(n)).capitalize()+". "
im=Image.new("RGB",(1200,700),(120,170,210)); d=ImageDraw.Draw(im)
for i in range(60): d.ellipse([random.randint(0,1200),random.randint(0,700)]*1+[1200,700],outline=(20,60,100+i))
im.save("/tmp/pic.jpg")
def docx(path,chapters):
    D=Document(); D.add_heading("Ferry service report",0)
    D.styles["Normal"].font.name="Calibri"; D.styles["Normal"].font.size=Pt(11)
    D.sections[0].header.paragraphs[0].text="Ferry service report"; 
    for c in range(chapters):
        D.add_heading(f"{c+1}. {sent(4)}",1)
        for k in range(4):
            p=D.add_paragraph()
            for j in range(6):
                r=p.add_run(sent()); r.bold=(j==1); r.italic=(j==3)
                if j==4: r.font.color.rgb=RGBColor(0x1F,0x4E,0x79)
        for b in range(3): D.add_paragraph(sent(8),style="List Bullet")
        for b in range(3): D.add_paragraph(sent(8),style="List Number")
        t=D.add_table(rows=6,cols=4); t.style="Light Grid Accent 1"
        for y in range(6):
            for x in range(4): t.cell(y,x).text=(f"Route {x}" if y==0 else str(random.randint(10,9999)))
        if c%4==0: D.add_picture("/tmp/pic.jpg",width=Cm(14))
    D.save(path)
docx("samples/report-short.docx",3); docx("samples/report-long.docx",70)
def xlsx(path,rows):
    wb=Workbook(); s=wb.active; s.title="Crossings"
    H=["Date","Route","Vessel","Passengers","Cars","Fare €","Revenue €","On time","Note"]
    s.append(H)
    for c in s[1]:
        c.font=Font(bold=True,color="FFFFFF"); c.fill=PatternFill("solid",fgColor="1F4E79"); c.alignment=Alignment(horizontal="center")
    thin=Side(style="thin",color="BFBFBF")
    for i in range(2,rows+2):
        s.append([datetime.date(2026,1,1)+datetime.timedelta(days=i//6),"Route "+random.choice("ABCDE"),random.choice(["Lautta","Saari","Meri"]),random.randint(0,480),random.randint(0,90),round(random.uniform(4,29),2),f"=D{i}*F{i}",random.random(),sent(5) if i%7==0 else None])
        if rows<5000:
            for c in s[i]: c.border=Border(bottom=thin)
        s.cell(i,1).number_format="dd.mm.yyyy"; s.cell(i,7).number_format='#,##0.00 "€"'; s.cell(i,8).number_format="0.0%"
    for k,w in zip("ABCDEFGHI",[12,10,10,12,8,9,14,9,40]): s.column_dimensions[k].width=w
    s.freeze_panes="A2"
    s.conditional_formatting.add(f"D2:D{rows+1}",DataBarRule("min",None,"max",None,color="638EC6"))
    s.conditional_formatting.add(f"H2:H{rows+1}",ColorScaleRule("min",None,"F8696B","percentile",50,"FFEB84","max",None,"63BE7B"))
    t=wb.create_sheet("Summary"); t["A1"]="Summary by route"; t["A1"].font=Font(size=16,bold=True); t.merge_cells("A1:D1")
    t.append(["Route","Passengers","Revenue","Share"])
    for n,r in enumerate("ABCDE"):
        y=n+3; t.append([f"Route {r}",f'=SUMIF(Crossings!B:B,A{y},Crossings!D:D)',f'=SUMIF(Crossings!B:B,A{y},Crossings!G:G)',f"=C{y}/SUM(C$3:C$7)"]); t.cell(y,4).number_format="0.0%"
    for K,at in ((BarChart,"A10"),(LineChart,"F10"),(PieChart,"A26")):
        c=K(); c.title=K.__name__; c.add_data(Reference(t,min_col=2,min_row=2,max_row=7),titles_from_data=True); c.set_categories(Reference(t,min_col=1,min_row=3,max_row=7)); c.height=7; c.width=11; t.add_chart(c,at)
    wb.save(path)
xlsx("samples/crossings.xlsx",400); xlsx("samples/crossings-50k.xlsx",50000)
P=Presentation()
for i in range(20):
    k=i%4
    if k==0:
        s=P.slides.add_slide(P.slide_layouts[1]); s.shapes.title.text=sent(4); b=s.placeholders[1].text_frame; b.text=sent(6)
        for _ in range(4): q=b.add_paragraph(); q.text=sent(6); q.level=random.randint(0,2)
    elif k==1:
        s=P.slides.add_slide(P.slide_layouts[5]); s.shapes.title.text="Passengers"; cd=CategoryChartData(); cd.categories=list("ABCDE")
        for z in ("2025","2026"): cd.add_series(z,[random.randint(20,90) for _ in range(5)])
        s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED,Inches(1),Inches(1.8),Inches(8),Inches(5),cd)
    elif k==2:
        s=P.slides.add_slide(P.slide_layouts[5]); s.shapes.title.text="Route map"; s.shapes.add_picture("/tmp/pic.jpg",Inches(.5),Inches(1.6),Inches(5))
        for z in range(6):
            a=s.shapes.add_shape([MSO_SHAPE.ROUNDED_RECTANGLE,MSO_SHAPE.CHEVRON,MSO_SHAPE.OVAL][z%3],Inches(6+z%2*1.8),Inches(1.8+z//2*1.5),Inches(1.6),Inches(1.2)); a.text=f"Stop {z+1}"; a.fill.solid(); a.fill.fore_color.rgb=PRGB(31,78+z*20,121)
    else:
        s=P.slides.add_slide(P.slide_layouts[5]); s.shapes.title.text="Timetable"; t=s.shapes.add_table(7,4,Inches(.7),Inches(1.8),Inches(8.5),Inches(4)).table
        for y in range(7):
            for x in range(4): t.cell(y,x).text=f"{random.randint(6,22)}:{random.randint(10,59)}" if y and x else f"Stop {x+y}"
P.save("samples/slides.pptx")
