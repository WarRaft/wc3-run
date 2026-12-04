// Prints Ghidra's C for the functions at the addresses given (hex, the
// script's arguments): `decompile.sh <dll> <addr>...`.
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;

public class Decompile extends GhidraScript {
    @Override
    public void run() throws Exception {
        DecompInterface d = new DecompInterface();
        d.openProgram(currentProgram);
        for (String a : getScriptArgs()) {
            Function f = getFunctionContaining(toAddr(Long.parseLong(a.replace("0x", ""), 16)));
            if (f == null) {
                println("no function at " + a);
                continue;
            }
            DecompileResults r = d.decompileFunction(f, 120, monitor);
            println("// " + f.getName() + " @ " + f.getEntryPoint());
            println(r.decompileCompleted() ? r.getDecompiledFunction().getC() : "failed: " + r.getErrorMessage());
        }
    }
}
