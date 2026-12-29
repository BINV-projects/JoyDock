#!/usr/bin/env python3
"""Готовит исходники SDL 3.4.22 для сборки: копия из кэша cargo плюс поддержка Flydigi Direwolf 3 и 4.
Номера моделей и коэффициенты гироскопа взяты из SDL 3.5 (Sam Lantinga, лицензия Zlib). Это изменённая версия SDL, не оригинал."""
import glob, os, shutil, sys
here = os.path.dirname(os.path.abspath(__file__)); out = os.path.join(here, '..', 'vendor', 'sdl3-src'); mark = os.path.join(out, '.joydock-1')
if os.path.exists(mark): sys.exit()
src = glob.glob(os.path.expanduser('~/.cargo/registry/src/*/sdl3-src-3.4.22'))
if not src: sys.exit('Нет sdl3-src 3.4.22 в кэше cargo. Выполните: cargo fetch')
os.makedirs(os.path.dirname(out), exist_ok=True); shutil.copytree(src[0], out, dirs_exist_ok=True)
def ed(p, *rs):
    p = os.path.join(out, 'SDL/src/joystick', p); s = open(p, encoding='utf-8').read()
    for a, b in rs:
        if s.count(a) < 1: sys.exit(f'{p}: не найдено {a[:70]!r}')
        s = s.replace(a, b, 1)
    open(p, 'w', encoding='utf-8').write(s)
ed('hidapi/SDL_hidapi_flydigi.h', ('SDL_FLYDIGI_VADER5_PRO,', 'SDL_FLYDIGI_VADER5_PRO,\n    SDL_FLYDIGI_DIREWOLF_3 = 33,\n    SDL_FLYDIGI_DIREWOLF_4,'))
ed('hidapi/SDL_hidapi_flydigi.c',
   ('    bool has_cz;\n', '    bool has_single_paddles; // JoyDock: Direwolf\n    bool has_cz;\n'),
   ('    case 128:\n    case 129:\n', '    case 95:\n        controller_type = SDL_FLYDIGI_DIREWOLF_3;\n        break;\n    case 132:\n        controller_type = SDL_FLYDIGI_DIREWOLF_4;\n        break;\n    case 128:\n    case 129:\n'),
   ('    default:\n        SDL_LogDebug(SDL_LOG_CATEGORY_INPUT, "Unknown FlyDigi', '''    case SDL_FLYDIGI_DIREWOLF_3:
    case SDL_FLYDIGI_DIREWOLF_4:
        HIDAPI_SetDeviceName(device, controller_type == SDL_FLYDIGI_DIREWOLF_3 ? "Flydigi Direwolf 3" : "Flydigi Direwolf 4");
        ctx->has_single_paddles = true;
        ctx->sensors_supported = true;
        ctx->accelScale = SDL_STANDARD_GRAVITY / 256.0f;
        ctx->gyroScale[0] = -DEG2RAD(132000.0f);
        ctx->gyroScale[1] = -DEG2RAD(130000.0f);
        ctx->gyroScale[2] = -DEG2RAD(2000.0f);
        break;
    default:
        SDL_LogDebug(SDL_LOG_CATEGORY_INPUT, "Unknown FlyDigi'''),
   ('    joystick->nbuttons = SDL_GAMEPAD_NUM_BASE_FLYDIGI_BUTTONS;\n', '    joystick->nbuttons = SDL_GAMEPAD_NUM_BASE_FLYDIGI_BUTTONS;\n    if (ctx->has_single_paddles) {\n        joystick->nbuttons = SDL_GAMEPAD_BUTTON_FLYDIGI_M2 + 5; // JoyDock: M1, M2 and four spare bits\n    }\n'))
p = os.path.join(out, 'SDL/src/joystick/hidapi/SDL_hidapi_flydigi.c'); s = open(p, encoding='utf-8').read()
i = s.index('static void HIDAPI_DriverFlydigi_HandleStatePacketV1'); j = s.index('#define READ_STICK_AXIS', i); part = s[i:j]
a = '        SDL_SendJoystickButton(timestamp, joystick, SDL_GAMEPAD_BUTTON_FLYDIGI_M3'; k = part.index(a); e = part.index('        if (ctx->has_cz)', k)
part = part[:k] + '''        if (ctx->has_single_paddles) {
            // JoyDock: у Direwolf нет M3, M4, C и Z. Свободные биты отдаём как есть, чтобы увидеть Turbo и FN
            SDL_SendJoystickButton(timestamp, joystick, SDL_GAMEPAD_BUTTON_FLYDIGI_M2 + 1, ((data[7] & 0x01) != 0));
            SDL_SendJoystickButton(timestamp, joystick, SDL_GAMEPAD_BUTTON_FLYDIGI_M2 + 2, ((data[7] & 0x02) != 0));
        } else {
''' + part[k:e] + '        }\n' + part[e:]
a = "        // The '+' button is used"; part = part.replace(a, '''        if (ctx->has_single_paddles) {
            SDL_SendJoystickButton(timestamp, joystick, SDL_GAMEPAD_BUTTON_FLYDIGI_M2 + 3, ((data[8] & 0x01) != 0));
            SDL_SendJoystickButton(timestamp, joystick, SDL_GAMEPAD_BUTTON_FLYDIGI_M2 + 4, ((data[8] & 0x10) != 0));
        }
''' + a, 1)
open(p, 'w', encoding='utf-8').write(s[:i] + part + s[j:])
ed('SDL_gamepad.c', ('            SDL_strlcat(mapping_string, "paddle1:b11,paddle2:b12,paddle3:b13,paddle4:b14,", sizeof(mapping_string));\n            if (guid.data[15] >= SDL_FLYDIGI_VADER2) {',
   '''            if (guid.data[15] == SDL_FLYDIGI_DIREWOLF_3 || guid.data[15] == SDL_FLYDIGI_DIREWOLF_4) {
                // JoyDock: одна пара лепестков. У Direwolf 3 левый M1, у Direwolf 4 правый
                SDL_strlcat(mapping_string, guid.data[15] == SDL_FLYDIGI_DIREWOLF_3 ? "paddle1:b12,paddle2:b11," : "paddle1:b11,paddle2:b12,", sizeof(mapping_string));
                SDL_strlcat(mapping_string, "misc2:b13,misc3:b14,misc4:b15,misc5:b16,", sizeof(mapping_string));
            } else {
                SDL_strlcat(mapping_string, "paddle1:b11,paddle2:b12,paddle3:b13,paddle4:b14,", sizeof(mapping_string));
            }
            if (guid.data[15] == SDL_FLYDIGI_DIREWOLF_3 || guid.data[15] == SDL_FLYDIGI_DIREWOLF_4) {
                // добавлено выше
            } else if (guid.data[15] >= SDL_FLYDIGI_VADER2) {'''))
open(mark, 'w').close(); print('SDL готов')
