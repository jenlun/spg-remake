; HARN.COM - TSR for the ground-truth harness (nasm -DATTR: dump attribute bytes):
;  * every ~2 s dumps the 80x25 text screen to LPT1 (like SCRDUMP)
;  * plays a keystroke script from C:\KEYS.BIN: pairs of u16 (delay in ticks, BIOS key
;    code) stuffed into the keyboard buffer with INT 16h AH=05 (works for Shift+F-keys).
org 100h
start:  jmp install
old08   dd 0
last    db 0
busy    db 0
kcount  dw 0
kptr    dw 0
kdelay  dw 0
fname   db 'C:\KEYS.BIN', 0

prn:    push dx
        mov ah, 0
        xor dx, dx
        int 17h
        pop dx
        ret

handler:
        pushf
        call far [cs:old08]
        push ax
        push bx
        push cx
        push dx
        push si
        push ds
        cmp byte [cs:busy], 0
        jne done
        mov byte [cs:busy], 1
        sti
        ; ---- key script
        cmp word [cs:kcount], 0
        je dump
        dec word [cs:kdelay]
        jnz dump
        mov si, [cs:kptr]
        mov cx, [cs:si+2]
        mov ah, 05h
        int 16h
        add si, 4
        mov [cs:kptr], si
        dec word [cs:kcount]
        mov ax, [cs:si]
        or ax, ax
        jnz .setd
        inc ax
.setd:  mov [cs:kdelay], ax
dump:   inc byte [cs:last]
        cmp byte [cs:last], 36
        jb out
        mov byte [cs:last], 0
        mov ax, 40h             ; dump the ACTIVE video page (BIOS 0040:004E = its offset)
        mov ds, ax
        mov si, [4Eh]
        mov ax, 0B800h
        mov ds, ax
        mov cx, 25
.row:   push cx
        mov cx, 80
.col:   lodsb
%ifdef ATTR
        lodsb                   ; ATTR build: print the attribute byte instead of the char
%else
        inc si
        cmp al, 0
        jne .ok
        mov al, ' '
%endif
.ok:    call prn
        loop .col
        mov al, 13
        call prn
        mov al, 10
        call prn
        pop cx
        loop .row
        mov al, '='
        call prn
        mov al, 13
        call prn
        mov al, 10
        call prn
out:    cli
        mov byte [cs:busy], 0
done:   pop ds
        pop si
        pop dx
        pop cx
        pop bx
        pop ax
        iret

kbuf:   times 4096 db 0

install:
        ; load key script (optional)
        mov ax, 3D00h
        mov dx, fname
        int 21h
        jc .nofile
        mov bx, ax
        mov ah, 3Fh
        mov cx, 4096
        mov dx, kbuf
        int 21h
        jc .close
        shr ax, 1
        shr ax, 1
        mov [kcount], ax
        mov word [kptr], kbuf
        mov ax, [kbuf]
        or ax, ax
        jnz .d
        inc ax
.d:     mov [kdelay], ax
.close: mov ah, 3Eh
        int 21h
.nofile:
        mov ax, 3508h
        int 21h
        mov [old08], bx
        mov [old08+2], es
        mov ax, 2508h
        mov dx, handler
        int 21h
        mov dx, install
        add dx, 15
        shr dx, 4
        mov ax, 3100h
        int 21h
