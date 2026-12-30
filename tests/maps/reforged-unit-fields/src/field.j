// One field's line: what it is, whether a set was taken, what it is after,
// what another of the same type has; each on an object of its own.
library ReforgedField requires ReforgedLines

    globals
        private constant real X = -1500.0
        private constant real Y = 1500.0
    endglobals

    private function B takes boolean b returns string
        if b then
            return "true"
        endif
        return "false"
    endfunction

    private function One takes integer kind returns unit
        return CreateUnit(Player(1), kind, X, Y, 0.0)
    endfunction

    public function UnitInt takes string name, unitintegerfield f, integer value returns nothing
        local unit u = One('Hamg')
        local unit other = One('Hamg')
        local integer was = BlzGetUnitIntegerField(u, f)
        local boolean done = BlzSetUnitIntegerField(u, f, value)
        call Say(name, I2S(was) + ", " + B(done) + ", " + I2S(BlzGetUnitIntegerField(u, f)) + ", " + I2S(BlzGetUnitIntegerField(other, f)))
        call RemoveUnit(u)
        call RemoveUnit(other)
        set u = null
        set other = null
    endfunction

    public function UnitReal takes string name, unitrealfield f, real value returns nothing
        local unit u = One('Hamg')
        local unit other = One('Hamg')
        local real was = BlzGetUnitRealField(u, f)
        local boolean done = BlzSetUnitRealField(u, f, value)
        call Say(name, R2S(was) + ", " + B(done) + ", " + R2S(BlzGetUnitRealField(u, f)) + ", " + R2S(BlzGetUnitRealField(other, f)))
        call RemoveUnit(u)
        call RemoveUnit(other)
        set u = null
        set other = null
    endfunction

    public function UnitBool takes string name, unitbooleanfield f returns nothing
        local unit u = One('Hamg')
        local unit other = One('Hamg')
        local boolean was = BlzGetUnitBooleanField(u, f)
        local boolean done = BlzSetUnitBooleanField(u, f, not was)
        call Say(name, B(was) + ", " + B(done) + ", " + B(BlzGetUnitBooleanField(u, f)) + ", " + B(BlzGetUnitBooleanField(other, f)))
        call RemoveUnit(u)
        call RemoveUnit(other)
        set u = null
        set other = null
    endfunction

    public function UnitText takes string name, unitstringfield f, string value returns nothing
        local unit u = One('Hamg')
        local unit other = One('Hamg')
        local string was = BlzGetUnitStringField(u, f)
        local boolean done = BlzSetUnitStringField(u, f, value)
        call Say(name, was + ", " + B(done) + ", " + BlzGetUnitStringField(u, f) + ", " + BlzGetUnitStringField(other, f))
        call RemoveUnit(u)
        call RemoveUnit(other)
        set u = null
        set other = null
    endfunction

    // A weapon's by 0, 1 and 2, the set of 0.
    public function WeaponInt takes string name, unitweaponintegerfield f, integer value returns nothing
        local unit u = One('hmtm')
        local string was = I2S(BlzGetUnitWeaponIntegerField(u, f, 0)) + " " + I2S(BlzGetUnitWeaponIntegerField(u, f, 1)) + " " + I2S(BlzGetUnitWeaponIntegerField(u, f, 2))
        local boolean done = BlzSetUnitWeaponIntegerField(u, f, 0, value)
        call Say(name, was + ", " + B(done) + ", " + I2S(BlzGetUnitWeaponIntegerField(u, f, 0)) + " " + I2S(BlzGetUnitWeaponIntegerField(u, f, 1)))
        call RemoveUnit(u)
        set u = null
    endfunction

    public function WeaponReal takes string name, unitweaponrealfield f, real value returns nothing
        local unit u = One('hmtm')
        local string was = R2S(BlzGetUnitWeaponRealField(u, f, 0)) + " " + R2S(BlzGetUnitWeaponRealField(u, f, 1)) + " " + R2S(BlzGetUnitWeaponRealField(u, f, 2))
        local boolean done = BlzSetUnitWeaponRealField(u, f, 0, value)
        call Say(name, was + ", " + B(done) + ", " + R2S(BlzGetUnitWeaponRealField(u, f, 0)) + " " + R2S(BlzGetUnitWeaponRealField(u, f, 1)))
        call RemoveUnit(u)
        set u = null
    endfunction

    public function WeaponBool takes string name, unitweaponbooleanfield f returns nothing
        local unit u = One('hmtm')
        local boolean is = BlzGetUnitWeaponBooleanField(u, f, 0)
        local string was = B(is) + " " + B(BlzGetUnitWeaponBooleanField(u, f, 1)) + " " + B(BlzGetUnitWeaponBooleanField(u, f, 2))
        local boolean done = BlzSetUnitWeaponBooleanField(u, f, 0, not is)
        call Say(name, was + ", " + B(done) + ", " + B(BlzGetUnitWeaponBooleanField(u, f, 0)) + " " + B(BlzGetUnitWeaponBooleanField(u, f, 1)))
        call RemoveUnit(u)
        set u = null
    endfunction

    public function WeaponText takes string name, unitweaponstringfield f, string value returns nothing
        local unit u = One('hmtm')
        local string was = BlzGetUnitWeaponStringField(u, f, 0) + " " + BlzGetUnitWeaponStringField(u, f, 1) + " " + BlzGetUnitWeaponStringField(u, f, 2)
        local boolean done = BlzSetUnitWeaponStringField(u, f, 0, value)
        call Say(name, was + ", " + B(done) + ", " + BlzGetUnitWeaponStringField(u, f, 0) + " " + BlzGetUnitWeaponStringField(u, f, 1))
        call RemoveUnit(u)
        set u = null
    endfunction

    public function ItemInt takes string name, itemintegerfield f, integer value returns nothing
        local item i = CreateItem('phea', X, Y)
        local item other = CreateItem('phea', X, Y)
        local integer was = BlzGetItemIntegerField(i, f)
        local boolean done = BlzSetItemIntegerField(i, f, value)
        call Say(name, I2S(was) + ", " + B(done) + ", " + I2S(BlzGetItemIntegerField(i, f)) + ", " + I2S(BlzGetItemIntegerField(other, f)))
        call RemoveItem(i)
        call RemoveItem(other)
        set i = null
        set other = null
    endfunction

    public function ItemReal takes string name, itemrealfield f, real value returns nothing
        local item i = CreateItem('phea', X, Y)
        local item other = CreateItem('phea', X, Y)
        local real was = BlzGetItemRealField(i, f)
        local boolean done = BlzSetItemRealField(i, f, value)
        call Say(name, R2S(was) + ", " + B(done) + ", " + R2S(BlzGetItemRealField(i, f)) + ", " + R2S(BlzGetItemRealField(other, f)))
        call RemoveItem(i)
        call RemoveItem(other)
        set i = null
        set other = null
    endfunction

    public function ItemBool takes string name, itembooleanfield f returns nothing
        local item i = CreateItem('phea', X, Y)
        local item other = CreateItem('phea', X, Y)
        local boolean was = BlzGetItemBooleanField(i, f)
        local boolean done = BlzSetItemBooleanField(i, f, not was)
        call Say(name, B(was) + ", " + B(done) + ", " + B(BlzGetItemBooleanField(i, f)) + ", " + B(BlzGetItemBooleanField(other, f)))
        call RemoveItem(i)
        call RemoveItem(other)
        set i = null
        set other = null
    endfunction

    public function ItemText takes string name, itemstringfield f, string value returns nothing
        local item i = CreateItem('phea', X, Y)
        local item other = CreateItem('phea', X, Y)
        local string was = BlzGetItemStringField(i, f)
        local boolean done = BlzSetItemStringField(i, f, value)
        call Say(name, was + ", " + B(done) + ", " + BlzGetItemStringField(i, f) + ", " + BlzGetItemStringField(other, f))
        call RemoveItem(i)
        call RemoveItem(other)
        set i = null
        set other = null
    endfunction

endlibrary
