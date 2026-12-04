// Puts in the names of a `<name> <address> f|l` file (symbols/*.ghidra.txt,
// written by `wc3-run symbols`): a function made where `f` and none is.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.symbol.SourceType;
import java.nio.file.*;

public class ImportNames extends GhidraScript {
    @Override
    public void run() throws Exception {
        int n = 0;
        for (String line : Files.readAllLines(Path.of(getScriptArgs()[0]))) {
            String[] p = line.trim().split("\\s+");
            if (p.length < 2) continue;
            Address a = toAddr(Long.parseLong(p[1].replace("0x", ""), 16));
            if (p.length > 2 && p[2].equals("f")) {
                var f = getFunctionAt(a);
                if (f == null) f = createFunction(a, p[0]);
                if (f != null) f.setName(p[0], SourceType.USER_DEFINED);
            } else {
                createLabel(a, p[0], true, SourceType.USER_DEFINED);
            }
            n++;
        }
        println(n + " names put in");
    }
}
