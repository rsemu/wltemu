#!/usr/bin/env python3
"""Disassemble frozen MicroPython modules of a Trezor core image, black-box.

Usage: python3 -I mpydis.py IMAGE.bin BASE MODULE.py [MODULE.py ...]
  BASE: the image's load address (0x0805E000 for a Safe 7 firmware, the
        Non-secure alias; 0x08060000 for the Model T).
  MODULE: a frozen module's source name, e.g. trezor/wire/thp/crypto.py
          ("list" prints every module's name).

Written for docs/wallets/trezor.md, *Safe 7: THP*: the Safe 7's THP
(2.9.3 - 2.12.5) is frozen bytecode. Only the image is read. The format is
MicroPython's own (MIT): a frozen module's raw code {kind, fun_data,
children}, the bytecode prelude (signature and size varints, the simple
name and argument names), and the v6 opcodes. Jump targets are relative
to the function's first opcode; JUMP_IF_*_OR_POP offsets are printed as
if signed (they are not), so read those targets with care. stdlib only.
"""
import sys,struct,os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qs, frozen  # noqa: E402
img=sys.argv[1]
B=int(sys.argv[2],0)
qs.BASE=frozen.BASE=B
b=open(img,'rb').read()
names,_=qs.load_qstrs(b)
mods=frozen.find_frozen_modules(b,names)
if sys.argv[3:]==['list']:
    print('\n'.join(sorted(mods)))
    sys.exit(0)
U=lambda o: struct.unpack_from('<I',b,o)[0]
BIN=['<','>','==','<=','>=','!=','in','is','exc_match','|=','^=','&=','<<=','>>=','+=','-=','*=','@=','//=','/=','%=','**=','|','^','&','<<','>>','+','-','*','@','//','/','%','**']
UN=['+','-','~','not','bool','len','hash','abs']
def uv(i):
    v=0
    while True:
        c=b[i];i+=1;v=(v<<7)|(c&0x7f)
        if not c&0x80: return v,i
def sv(i):
    v=-1 if b[i]&0x40 else 0
    while True:
        c=b[i];i+=1;v=(v<<7)|(c&0x7f)
        if not c&0x80: return v,i
def inr(p): return B<=p<B+len(b)
def objrepr(p):
    if p&1: 
        v=p>>1
        if v&0x40000000: v-=0x80000000
        return 'int:%d'%v
    if p&3==2: return 'qstr:%s'%names[p>>3] if (p>>3)<len(names) else 'imm:%x'%p
    if not inr(p): return 'ptr:%08x'%p
    o=p-B
    t,h,l,d=struct.unpack_from('<4I',b,o)
    if inr(d) and l<4096:
        s=b[d-B:d-B+l]
        return 'obj(%s)'%(repr(s) if any(c<32 or c>126 for c in s) else repr(s.decode()))
    # int (mpz) or float or tuple
    return 'obj@%08x[%08x %08x %08x %08x]'%(p,t,h,l,d)
def dis(rcoff,qt,ot,depth,seen):
    q=lambda i: names[struct.unpack_from('<H',b,qt+2*i)[0]]
    kind,fd,ch=struct.unpack_from('<III',b,rcoff)
    if kind&7!=2:
        print('  '*depth+'<rc kind %x>'%kind);return
    i=fd-B
    z=b[i];i+=1
    S=(z>>3)&0xf;E=(z>>2)&1;F=0;A=z&3;K=0;D=0;n=0
    while z&0x80:
        z=b[i];i+=1
        S|=(z&0x30)<<(2*n);E|=(z&2)<<n;F|=((z&0x40)>>6)<<n;A|=(z&4)<<n;K|=((z&8)>>3)<<n;D|=(z&1)<<n;n+=1
    I=C=0;n=0
    while True:
        z=b[i];i+=1;C|=(z&1)<<n;I|=((z&0x7e)>>1)<<(6*n);n+=1
        if not z&0x80:break
    info=i
    nm,j=uv(i); name=q(nm)
    args=[]
    for _ in range(A+K):
        a,j=uv(j);args.append(q(a))
    i=info+I
    cells=list(b[i:i+C]);i+=C
    ind='  '*depth
    print(f'{ind}def {name}({", ".join(args)})  # A={A} K={K} D={D} F={F} cells={cells} @{fd:08x}')
    code_start=i
    children=[]
    maxt=0
    while True:
        st=i;op=b[i];i+=1;hi=op>>4;s=None
        if op in (0x10,0x11,0x12,0x13,0x14,0x15,0x16,0x17,0x18,0x19,0x1a,0x1b,0x1c):
            v,i=uv(i);s={0x10:'LOAD_CONST_STRING',0x11:'LOAD_NAME',0x12:'LOAD_GLOBAL',0x13:'LOAD_ATTR',0x14:'LOAD_METHOD',0x15:'LOAD_SUPER_METHOD',0x16:'STORE_NAME',0x17:'STORE_GLOBAL',0x18:'STORE_ATTR',0x19:'DELETE_NAME',0x1a:'DELETE_GLOBAL',0x1b:'IMPORT_NAME',0x1c:'IMPORT_FROM'}[op]+' '+q(v)
        elif op==0x22: v,i=sv(i);s='LOAD_INT %d'%v
        elif op==0x23: v,i=uv(i);s='LOAD_CONST_OBJ '+objrepr(U(ot+4*v))
        elif hi in(2,3):
            v,i=uv(i)
            nm={0x20:'MAKE_CLOSURE',0x21:'MAKE_CLOSURE_DEFARGS',0x24:'LOAD_FAST',0x25:'LOAD_DEREF',0x26:'STORE_FAST',0x27:'STORE_DEREF',0x28:'DELETE_FAST',0x29:'DELETE_DEREF',0x2a:'BUILD_TUPLE',0x2b:'BUILD_LIST',0x2c:'BUILD_MAP',0x2d:'BUILD_SET',0x2e:'BUILD_SLICE',0x2f:'STORE_COMP',0x30:'UNPACK_SEQUENCE',0x31:'UNPACK_EX',0x32:'MAKE_FUNCTION',0x33:'MAKE_FUNCTION_DEFARGS',0x34:'CALL_FUNCTION',0x35:'CALL_FUNCTION_VAR_KW',0x36:'CALL_METHOD',0x37:'CALL_METHOD_VAR_KW'}.get(op,'op%02x'%op)
            if op in(0x34,0x35,0x36,0x37): s='%s pos=%d kw=%d'%(nm,v&0xff,v>>8)
            else: s='%s %d'%(nm,v)
            if op in(0x20,0x21,0x32,0x33): children.append(v)
            if op in(0x20,0x21): s+=' ncl=%d'%b[i];i+=1
        elif hi==4:
            v=b[i];i+=1
            if v&0x80: v=(v&0x7f)|(b[i]<<7);i+=1;big=True
            else: big=False
            if op in(0x40,0x42,0x43,0x44,0x45,0x46):
                v-= 0x4000 if big else 0x40
            nm={0x40:'UNWIND_JUMP',0x42:'JUMP',0x43:'POP_JUMP_IF_TRUE',0x44:'POP_JUMP_IF_FALSE',0x45:'JUMP_IF_TRUE_OR_POP',0x46:'JUMP_IF_FALSE_OR_POP',0x47:'SETUP_WITH',0x48:'SETUP_EXCEPT',0x49:'SETUP_FINALLY',0x4a:'POP_EXCEPT_JUMP',0x4b:'FOR_ITER'}.get(op,'op%02x'%op)
            s='%s ->%d'%(nm,i+v-code_start)
            maxt=max(maxt,i+v)
            if op==0x40: s+=' n=%d'%b[i];i+=1
        elif 0x50<=op<=0x6f:
            s={0x50:'FALSE',0x51:'NONE',0x52:'TRUE',0x53:'LOAD_NULL',0x54:'LOAD_BUILD_CLASS',0x55:'LOAD_SUBSCR',0x56:'STORE_SUBSCR',0x57:'DUP_TOP',0x58:'DUP_TOP_TWO',0x59:'POP_TOP',0x5a:'ROT_TWO',0x5b:'ROT_THREE',0x5c:'WITH_CLEANUP',0x5d:'END_FINALLY',0x5e:'GET_ITER',0x5f:'GET_ITER_STACK',0x62:'STORE_MAP',0x63:'RETURN',0x64:'RAISE_LAST',0x65:'RAISE_OBJ',0x66:'RAISE_FROM',0x67:'YIELD_VALUE',0x68:'YIELD_FROM',0x69:'IMPORT_STAR'}.get(op)
            if s is None: s='?op%02x'%op
        elif 0x70<=op<=0xaf: s='INT %d'%(op-0x80)
        elif 0xb0<=op<=0xbf: s='LOAD_FAST %d'%(op-0xb0)
        elif 0xc0<=op<=0xcf: s='STORE_FAST %d'%(op-0xc0)
        elif 0xd0<=op<=0xd6: s='UNARY '+UN[op-0xd0]
        elif op>=0xd7: k=op-0xd7; s='BINARY '+(BIN[k] if k<len(BIN) else str(k))
        else: s='?op%02x'%op
        print(f'{ind}  {st-code_start:4d} {s}')
        if op==0x63 or op in (0x64,0x65,0x66):
            # stop at end: heuristic: end when we pass the info of the last jump target
            pass
        # end detection: raw code's fun_data length unknown; stop when next byte region is another prelude? use child limit
        if op in (0x63,0x64,0x65,0x66,0x42) and i>maxt: break
        if i>=END.get(fd,1<<40): break
        if st-code_start>20000: break
    for c in sorted(set(children)):
        dis(U(ch-B+4*c)-B,qt,ot,depth+1,seen)
# compute function end boundaries: collect all fun_data addresses of all raw codes in module, sort
END={}
def collect(rcoff,acc,depth=0):
    if depth>40 or rcoff in acc: return
    kind,fd,ch=struct.unpack_from('<III',b,rcoff)
    if kind&7!=2: return
    acc[rcoff]=fd
    if ch and inr(ch):
        k=0
        while True:
            p=U(ch-B+4*k)
            if not inr(p): break
            po=p-B
            kk,fd2,ch2=struct.unpack_from('<III',b,po)
            if kk&7!=2 or not inr(fd2): break
            collect(po,acc,depth+1);k+=1
            if k>200: break
allfd=set()
for m in mods.values():
    acc={}
    collect(m[3],acc)
    allfd|=set(acc.values())
# also raw code structs themselves bound fun_data
allfd=sorted(allfd)
# end of each fun_data = next fun_data start or next rc struct; approximate with next fun_data
for a,nxt in zip(allfd,allfd[1:]+[allfd[-1]+100000]): END[a]=nxt-B
for name in sys.argv[3:]:
    off,qt,ot,rc=mods[name]
    print('#### '+name)
    dis(rc,qt,ot,0,set())
