// Reforged's natives that UjAPI hasn't, of those it has.
library ReforgedShim

    private function Lean takes destructable d, real roll, real pitch returns destructable
        call SetDestructablePitch(d, pitch)
        call SetDestructableRoll(d, roll)
        return d
    endfunction

    function SetDestructableColor takes destructable d, playercolor c returns nothing
        call SetDestructablePlayerColour(d, c)
    endfunction

    private function Color takes destructable d, playercolor c returns destructable
        call SetDestructableColor(d, c)
        return d
    endfunction

    function SetDestructableVertexColor takes destructable d, integer r, integer g, integer b, integer a returns nothing
        call SetDestructableVertexColour(d, r, g, b, a)
    endfunction

    function BlzCreateDestructablePitchRoll takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation returns destructable
        return Lean(CreateDestructable(id, x, y, face, scale, variation), roll, pitch)
    endfunction

    function BlzCreateDestructablePitchRollWithColor takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, playercolor c returns destructable
        return Color(Lean(CreateDestructable(id, x, y, face, scale, variation), roll, pitch), c)
    endfunction

    function BlzCreateDestructableWithColor takes integer id, real x, real y, real face, real scale, integer variation, playercolor c returns destructable
        return Color(CreateDestructable(id, x, y, face, scale, variation), c)
    endfunction

    function BlzCreateDestructableWithSkinColor takes integer id, real x, real y, real face, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(BlzCreateDestructableWithSkin(id, x, y, face, scale, variation, skin), c)
    endfunction

    function BlzCreateDestructableWithSkinPitchRoll takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skin returns destructable
        return Lean(BlzCreateDestructableWithSkin(id, x, y, face, scale, variation, skin), roll, pitch)
    endfunction

    function BlzCreateDestructableWithSkinPitchRollColor takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(Lean(BlzCreateDestructableWithSkin(id, x, y, face, scale, variation, skin), roll, pitch), c)
    endfunction

    function BlzCreateDestructableZPitchRoll takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation returns destructable
        return Lean(CreateDestructableZ(id, x, y, z, face, scale, variation), roll, pitch)
    endfunction

    function BlzCreateDestructableZPitchRollWithColor takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, playercolor c returns destructable
        return Color(Lean(CreateDestructableZ(id, x, y, z, face, scale, variation), roll, pitch), c)
    endfunction

    function BlzCreateDestructableZWithColor takes integer id, real x, real y, real z, real face, real scale, integer variation, playercolor c returns destructable
        return Color(CreateDestructableZ(id, x, y, z, face, scale, variation), c)
    endfunction

    function BlzCreateDestructableZWithSkinColor takes integer id, real x, real y, real z, real face, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(BlzCreateDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), c)
    endfunction

    function BlzCreateDestructableZWithSkinPitchRoll takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skin returns destructable
        return Lean(BlzCreateDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), roll, pitch)
    endfunction

    function BlzCreateDestructableZWithSkinPitchRollColor takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(Lean(BlzCreateDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), roll, pitch), c)
    endfunction

    function BlzCreateDeadDestructablePitchRoll takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation returns destructable
        return Lean(CreateDeadDestructable(id, x, y, face, scale, variation), roll, pitch)
    endfunction

    function BlzCreateDeadDestructablePitchRollWithColor takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, playercolor c returns destructable
        return Color(Lean(CreateDeadDestructable(id, x, y, face, scale, variation), roll, pitch), c)
    endfunction

    function BlzCreateDeadDestructableWithColor takes integer id, real x, real y, real face, real scale, integer variation, playercolor c returns destructable
        return Color(CreateDeadDestructable(id, x, y, face, scale, variation), c)
    endfunction

    function BlzCreateDeadDestructableWithSkinColor takes integer id, real x, real y, real face, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(BlzCreateDeadDestructableWithSkin(id, x, y, face, scale, variation, skin), c)
    endfunction

    function BlzCreateDeadDestructableWithSkinPitchRoll takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skin returns destructable
        return Lean(BlzCreateDeadDestructableWithSkin(id, x, y, face, scale, variation, skin), roll, pitch)
    endfunction

    function BlzCreateDeadDestructableWithSkinPitchRollColor takes integer id, real x, real y, real face, real roll, real pitch, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(Lean(BlzCreateDeadDestructableWithSkin(id, x, y, face, scale, variation, skin), roll, pitch), c)
    endfunction

    function BlzCreateDeadDestructableZPitchRoll takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation returns destructable
        return Lean(CreateDeadDestructableZ(id, x, y, z, face, scale, variation), roll, pitch)
    endfunction

    function BlzCreateDeadDestructableZPitchRollWithColor takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, playercolor c returns destructable
        return Color(Lean(CreateDeadDestructableZ(id, x, y, z, face, scale, variation), roll, pitch), c)
    endfunction

    function BlzCreateDeadDestructableZWithColor takes integer id, real x, real y, real z, real face, real scale, integer variation, playercolor c returns destructable
        return Color(CreateDeadDestructableZ(id, x, y, z, face, scale, variation), c)
    endfunction

    function BlzCreateDeadDestructableZWithSkinColor takes integer id, real x, real y, real z, real face, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(BlzCreateDeadDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), c)
    endfunction

    function BlzCreateDeadDestructableZWithSkinPitchRoll takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skin returns destructable
        return Lean(BlzCreateDeadDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), roll, pitch)
    endfunction

    function BlzCreateDeadDestructableZWithSkinPitchRollColor takes integer id, real x, real y, real z, real face, real roll, real pitch, real scale, integer variation, integer skin, playercolor c returns destructable
        return Color(Lean(BlzCreateDeadDestructableZWithSkin(id, x, y, z, face, scale, variation, skin), roll, pitch), c)
    endfunction

    function BlzGetNumDoodads takes nothing returns integer
        return GetDoodadCount()
    endfunction

    function BlzGetDoodadId takes integer i returns integer
        return GetDoodadTypeId(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadVariation takes integer i returns integer
        return 0
    endfunction

    function BlzGetDoodadX takes integer i returns real
        return GetDoodadX(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadY takes integer i returns real
        return GetDoodadY(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadZ takes integer i returns real
        return GetDoodadZ(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadScaleX takes integer i returns real
        return GetDoodadMatrixScaleX(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadScaleY takes integer i returns real
        return GetDoodadMatrixScaleY(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadScaleZ takes integer i returns real
        return GetDoodadMatrixScaleZ(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadYaw takes integer i returns real
        return GetDoodadYaw(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadPitch takes integer i returns real
        return GetDoodadPitch(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadRoll takes integer i returns real
        return GetDoodadRoll(GetDoodadByIndex(i))
    endfunction

    function BlzGetDoodadIsUsingModelAxes takes integer i returns boolean
        return false
    endfunction

    function BlzSetSingleDoodadAnimation takes integer i, string name, boolean random returns nothing
        call SetDoodadAnimationEx(GetDoodadByIndex(i), name)
    endfunction

    function BlzSetSingleDoodadColor takes integer i, playercolor c returns nothing
        call SetDoodadPlayerColour(GetDoodadByIndex(i), c)
    endfunction

    globals
        private playercolor color
    endglobals

    private function Paint takes nothing returns nothing
        call SetDoodadPlayerColour(GetEnumDoodad(), color)
    endfunction

    function SetDoodadColor takes real x, real y, real radius, integer id, boolean nearest, playercolor c returns nothing
        set color = c
        call EnumDoodadsInRangeEx(x, y, radius, id, nearest, null, function Paint)
    endfunction

    function SetDoodadColorRect takes rect r, integer id, playercolor c returns nothing
        set color = c
        call EnumDoodadsInRectEx(r, id, false, null, function Paint)
    endfunction

endlibrary
