# Рисует боковую панель для каждого шага в трёх масштабах экрана
from playwright.sync_api import sync_playwright
from PIL import Image
import io
STEPS=['Приветствие','Описание','Папка','Установка','Готово']
def html(n):
    gap=[48,36,22,8,-28][n]; done=n==4
    li=''.join(f'<li class="{"now" if i==n else "past" if i<n else ""}"><b>{"✓" if i<n or done else i+1}</b>{t}</li>' for i,t in enumerate(STEPS))
    return f'''<style>*{{box-sizing:border-box}}body{{margin:0;width:260px;height:500px;background:#0e1322;font-family:Inter;color:#8e97ab;overflow:hidden;position:relative}}
    .g{{position:absolute;left:-95px;top:-85px;width:450px;height:450px;border-radius:50%;background:radial-gradient(circle,rgba(37,99,235,{.62 if done else .16+n*.08}),transparent 64%)}}
    .r{{position:absolute;top:92px;left:0;right:0;display:flex;justify-content:center}}.r i{{width:88px;height:88px;border-radius:50%;border:12px solid #fafafa;flex:none}}.r i+i{{border-color:#3b82f6;margin-left:{gap}px}}
    ul{{position:absolute;left:32px;bottom:30px;margin:0;padding:0;list-style:none;display:flex;flex-direction:column;gap:12px;font-size:14px;font-weight:500}}li{{display:flex;align-items:center;gap:12px}}
    b{{width:26px;height:26px;border-radius:50%;background:#1d2438;font-size:12px;display:flex;align-items:center;justify-content:center;color:#b6bed0}}.now{{color:#fafafa;font-weight:600}}.now b{{background:#2563eb;color:#fff}}.past{{color:#c4cad8}}.past b{{background:#1e3a8a;color:#fff}}</style>
    <div class="g"></div><div class="r"><i></i><i></i></div><ul>{li}</ul>'''
with sync_playwright() as p:
    b=p.chromium.launch()
    for s,k in ((1,100),(1.5,150),(2,200)):
        pg=b.new_page(viewport={'width':260,'height':500},device_scale_factor=s)
        for n in range(5):
            pg.set_content(html(n)); pg.wait_for_timeout(60)
            Image.open(io.BytesIO(pg.screenshot())).convert('RGB').save(f'art/s{n+1}-{k}.bmp')
