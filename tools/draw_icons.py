# Draws the icons into assets/icons/. Run from the project folder: python3 tools/draw_icons.py
# Tools are flat shapes of one colour on a grid of 24, coloured by the theme. Signals keep the colours of their lamps.
W='#FFFFFF'
def save(name,body):
    open(f'assets/icons/{name}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke-linecap="butt" stroke-linejoin="miter">{body}</svg>\n')
def line(d,w=2,c=W): return f'<path d="{d}" stroke="{c}" stroke-width="{w}"/>'
def fill(d,c=W): return f'<path d="{d}" fill="{c}" fill-rule="evenodd"/>'
def circ(x,y,r,c=W): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}"/>'
def rect(x,y,w,h,c=W,r=0): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{c}"/>'

save('lay',line('M8 2V22M16 2V22')+line('M4 5H20M4 12H20M4 19H20',2.4))
save('crossover',line('M5 2V22M19 2V22')+line('M5 18L19 6'))
save('refit',fill('M20.6 6.2a5.6 5.6 0 0 1-7.4 6.9L6.4 20a2.3 2.3 0 0 1-3.3-3.3L10 10a5.6 5.6 0 0 1 6.900-7.400L13.700 5.800l.8 3.800 3.800.8z'))
save('remove',fill('M9 2h6v2h5v2.500H4V4h5zM5.500 8h13l-1 14h-11zM9 10.500v9h1.800v-9zM13.200 10.500v9H15v-9z'))
save('signal',fill('M7.500 1h9v13h-9zM12 2.700a2 2 0 1 0 .01 0M12 8.300a2 2 0 1 0 .01 0')+line('M12 14V21')+line('M8 22H16'))
save('route',line('M5 19V13H19V6')+circ(5,20,2.6)+fill('M14.500 8L19 1.500 23.500 8z'))
save('occupy',rect(3,6,18,8)+line('M2 18H22M2 21.500H22',1.6))
save('train',fill('M7 2h10l2.500 4v12h-15V6zM7 7v4.500h4.200V7zM12.800 7v4.500H17V7zM7.800 13.800a1.300 1.300 0 1 0 .01 0M16.200 13.800a1.300 1.300 0 1 0 .01 0')+line('M8 18L5 22M16 18L19 22'))
save('platform',fill('M2 3h20v3H2z')+rect(11,6,2,11)+fill('M4 17h18v4H2v-2h2z'))
save('building',fill('M2 11L7 6.500V2h2v2.700L12 2l10 9v1.500H2zM4 13.500h16V22h-5.500v-6h-5v6H4z'))
save('tree',circ(12,9,7.5)+fill('M11 14h2v8h-2zM8 21h8v1.500H8z'))
save('scenery',circ(6,8.5,5)+fill('M5.100 12h1.800v8H5.100z')+fill('M10.500 12.500L16.800 7L23 12.500V20H18.600v-4.500h-3.600V20H10.500z')+rect(1,20.500,22,1.8))
save('ground',fill('M2 9.500H22V21H2z')+line('M4 9.500L5 4M8 9.500L8.500 3M12.500 9.500L12 4.500M16 9.500L17 3M20 9.500L20.500 5',1.6)+circ(7,14.500,1.500,'#7D8589')+circ(13,17.500,1.800,'#7D8589')+circ(18,13.500,1.300,'#7D8589'))
save('grid',line('M3 2V22M9 2V22M15 2V22M21 2V22M2 3H22M2 9H22M2 15H22M2 21H22',1.6))
save('graph',line('M3 2V21H22')+line('M5 18L11 6L15 13L21 4',2.2))
save('save',fill('M3 3h14.500L21 6.500V21H3zM7 4.500v5h9v-5zM6.500 13v6.500h11V13zM13 5.300h2v3.300h-2z'))
save('pause',rect(5.5,4,4.5,16)+rect(14,4,4.5,16))
save('play',fill('M7 3.500L19.500 12L7 20.500z'))
save('fast',fill('M3 4.500L12 12L3 19.500zM12 4.500L21 12L12 19.500z'))
save('fastest',fill('M1 5.500L8 12L1 18.500zM8 5.500L15 12L8 18.500zM15 5.500L22 12L15 18.500z'))
save('crosswalk',''.join(rect(x,8,2.6,8) for x in (2,7.1,12.2,17.300))+line('M2 4H22M2 20H22',1.6))
save('tunnel',fill('M2 21V11a10 9 0 0 1 20 0v10h-4.500V12a5.500 5 0 0 0-11 0v9z')+line('M10.500 21L11.300 14M13.500 21L12.700 14',1.4))
save('undo',line('M8 6H14A5.500 5.500 0 0 1 14 18H7',2.4)+fill('M9 .8V11.200L2 6z'))
save('fleet',''.join(rect(2,y,5,4)+line(f'M9 {y+2}H22') for y in (3,10,17)))
save('close',line('M5 5L19 19M19 5L5 19',2.8))
save('menu',line('M3 5H21M3 12H21M3 19H21',3))
save('uncouple',line('M1 12H7M17 12H23',3)+line('M9 5L15 19',2))
def eight(x,y): return f'<circle cx="{x}" cy="{y-1.900}" r="1.500" stroke="#111" stroke-width="1.200"/><circle cx="{x}" cy="{y+1.700}" r="1.900" stroke="#111" stroke-width="1.200"/>'
def zero(x,y): return f'<ellipse cx="{x}" cy="{y}" rx="1.900" ry="3.400" stroke="#111" stroke-width="1.200"/>'

# A dark head with only the lamps the type can light.
R,G,Y,B,O='#FF5244','#45E070','#FFCB3A','#5C8BFF','#4A5157'
def lamps(name,colours):
    n=len(colours); step=min(6,20/n); r=min(2.500,step*0.42); h=step*n+2; top=12-h/2
    save(name,rect(7.500,top,9,h,'#14181B',3)+''.join(circ(12,top+1+step*(i+0.5),r,c) for i,c in enumerate(colours)))
lamps('signal_entry',(Y,G,R,W,O)); lamps('signal_exit',(O,G,R,W)); lamps('signal_route',(Y,O,R,W)); lamps('signal_block',(Y,G,R))
lamps('signal_distant',(Y,G)); lamps('signal_repeater',(Y,G,W)); lamps('signal_shunting',(W,B))
def board(name,back,arrow): save(name,rect(3,4,18,16,back)+fill('M18 10.500H12V6.500L5.500 12L12 17.500V13.500H18z',arrow))
board('etcs_stop','#2459C7','#FFD02E'); board('etcs_block','#2459C7',W); board('etcs_location','#F2F4F7','#14181B')
save('speed_board',rect(2,6,20,12,'#F2F4F7')+eight(8.500,12)+zero(15.500,12))
save('speed_warning',fill('M1.500 3H22.500L12 21z','#FFD02E')+eight(12,8.800))

# Hangs over locomotives without power.
save('no_power','<path d="M12 2.500L22.500 21H1.500z" fill="#E0241B" stroke="#FFFFFF" stroke-width="1.800" style="stroke-linejoin:round"/>'
     +fill('M13.600 7L8.200 14.300H11.300L10.200 19.300L15.800 12.300H12.700z'))

# The ČD logo, traced from a photograph of 362 057: two parallel lines form both letters.
open('assets/icons/cd_logo.svg','w').write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" fill="none" stroke-linejoin="round">'
  '<g transform="scale(0.0889) translate(0 80)" stroke="#FFFFFF" stroke-width="38" stroke-linecap="butt"><path d="M155 103 H320"/>'
  '<path d="M320 165 H230 C150 165 110 215 110 300 V340 C110 420 160 465 240 465 H470 C570 465 615 390 615 300 V210 C615 130 570 90 500 90 H352 V330"/>'
  '<path d="M320 235 H245 C190 235 178 265 178 310 V330 C178 375 200 390 245 390 H460 C520 390 545 350 545 290 V215 C545 175 530 160 490 160 H420 V330"/></g></svg>\n')
