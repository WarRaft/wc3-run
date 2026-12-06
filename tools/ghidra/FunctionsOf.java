// Prints, for each address given (hex, the script's arguments), the
// function containing it: `<address> <entry> <name>` (a profile's samples
// summed by function): `functions.sh <dll> <addr>...`.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;

public class FunctionsOf extends GhidraScript {
    @Override
    public void run() throws Exception {
        for (String a : getScriptArgs()) {
            Function f = getFunctionContaining(toAddr(Long.parseLong(a.replace("0x", ""), 16)));
            println(a + " " + (f == null ? "-" : f.getEntryPoint() + " " + f.getName()));
        }
    }
}
