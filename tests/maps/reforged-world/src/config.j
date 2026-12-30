// The enemies' start locations asked for in config, among 1.26a's own, as in a
// map of Reforged's World Editor; added to the config the build makes.
function config takes nothing returns nothing
    call SetStartLocPrioCount(0, 1)
    call SetStartLocPrio(0, 0, 1, MAP_LOC_PRIO_HIGH)
    call SetEnemyStartLocPrioCount(0, 1)
    call SetEnemyStartLocPrio(0, 0, 1, MAP_LOC_PRIO_HIGH)
    call SetStartLocPrioCount(1, 1)
    call SetStartLocPrio(1, 0, 0, MAP_LOC_PRIO_LOW)
    call SetEnemyStartLocPrioCount(1, 1)
    call SetEnemyStartLocPrio(1, 0, 0, MAP_LOC_PRIO_LOW)
endfunction
