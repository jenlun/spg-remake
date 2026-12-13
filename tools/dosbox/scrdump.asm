; SCRDUMP.COM - TSR: every ScrollLock toggle dumps the 80x25 text screen to LPT1.
org 100h
start:  jmp install
old1c   dd 0
last    db 0
busy    db 0

prn:    ; print AL via BIOS INT 17h, LPT1
        push dx
        mov ah, 0
        xor dx, dx
        int 17h
        pop dx
        ret

handler:
        pushf
        call far [cs:old1c]
        push ax
        push bx
        push cx
        push dx
        push si
        push ds
        cmp byte [cs:busy], 0
        jne done
        inc byte [cs:last]
        cmp byte [cs:last], 36
        jb done
        mov byte [cs:last], 0
        mov byte [cs:busy], 1
        sti
        mov ax, 0B800h
        mov ds, ax
        xor si, si
        mov cx, 25
.row:   push cx
        mov cx, 80
.col:   lodsb
        inc si
        cmp al, 0
        jne .ok
        mov al, ' '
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
        cli
        mov byte [cs:busy], 0
done:   pop ds
        pop si
        pop dx
        pop cx
        pop bx
        pop ax
        iret

install:
        mov ax, 3508h
        int 21h
        mov [old1c], bx
        mov [old1c+2], es
        mov ax, 2508h
        mov dx, handler
        int 21h
        mov dx, install
        add dx, 15
        shr dx, 4
        mov ax, 3100h
        int 21h
