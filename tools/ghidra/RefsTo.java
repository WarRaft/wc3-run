// Prints, for each address given (hex, the script's arguments), the places
// that refer to it and the function each is in: `<address> <from>
// <function entry> <name>` (`refs.sh <dll> <addr>...`).
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.Reference;

public class RefsTo extends GhidraScript {
    @Override
    public void run() throws Exception {
        for (String a : getScriptArgs()) {
            for (Reference r : getReferencesTo(toAddr(Long.parseLong(a.replace("0x", ""), 16)))) {
                Function f = getFunctionContaining(r.getFromAddress());
                println(a + " " + r.getFromAddress() + " " + (f == null ? "-" : f.getEntryPoint() + " " + f.getName()));
            }
        }
    }
}
