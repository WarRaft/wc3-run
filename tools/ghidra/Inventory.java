// Every function of the program, a line each, to the file given (the
// script's first argument): what decides whether it can be written again
// whole. `inventory.sh <dll> <out.tsv>`; wc3-run's `inventory` reads it.
//
// Columns (tab-separated): entry, size (bytes of its body), instructions,
// name, the callees called directly or jumped to (another function's
// entry: a tail call, a thunk's target; comma-separated), indirect
// calls (through a register or memory not an import), imports called
// (DLL!name, comma-separated), constants read (distinct addresses in
// read-only data), globals read, globals written (distinct addresses in
// writable data), x87
// instructions, the source files named by strings it refers to (an
// assertion's __FILE__: comma-separated), Ghidra's calling convention,
// thunk (1/0).
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.data.StringDataInstance;
import ghidra.program.model.listing.*;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.*;
import java.io.PrintWriter;
import java.util.*;

public class Inventory extends GhidraScript {
    @Override
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        Listing listing = currentProgram.getListing();
        FunctionManager fm = currentProgram.getFunctionManager();
        ReferenceManager rm = currentProgram.getReferenceManager();
        try (PrintWriter w = new PrintWriter(out, "UTF-8")) {
            for (Function f : fm.getFunctions(true)) {
                if (monitor.isCancelled()) break;
                TreeSet<String> callees = new TreeSet<>(), imports = new TreeSet<>(), files = new TreeSet<>();
                HashSet<Address> consts = new HashSet<>(), reads = new HashSet<>(), writes = new HashSet<>();
                int ins = 0, indirect = 0, x87 = 0;
                for (Instruction i : listing.getInstructions(f.getBody(), true)) {
                    ins++;
                    String m = i.getMnemonicString().toUpperCase();
                    if (m.startsWith("F")) x87++;
                    boolean call = i.getFlowType().isCall();
                    boolean resolved = false;
                    for (Reference r : i.getReferencesFrom()) {
                        Address to = r.getToAddress();
                        RefType t = r.getReferenceType();
                        if (to.isExternalAddress() || t.isCall() && isImport(to)) {
                            imports.add(importName(to));
                            resolved = true;
                            continue;
                        }
                        // A jump to another function's entry: a tail call.
                        if (t.isJump() && !call && !to.equals(f.getEntryPoint()) && fm.getFunctionAt(to) != null) {
                            callees.add(to.toString());
                            continue;
                        }
                        if (t.isCall() || call && t.isFlow()) {
                            Function g = fm.getFunctionAt(to);
                            if (g != null && g.isThunk() && g.getThunkedFunction(true) != null && g.getThunkedFunction(true).isExternal()) {
                                imports.add(importName(g.getThunkedFunction(true).getEntryPoint()));
                            } else {
                                callees.add(to.toString());
                            }
                            resolved = true;
                            continue;
                        }
                        if (t.isData() && to.isMemoryAddress()) {
                            MemoryBlock b = currentProgram.getMemory().getBlock(to);
                            if (b == null || b.isExecute() && !t.isRead()) continue;
                            Data d = listing.getDataContaining(to);
                            if (d != null && d.hasStringValue()) {
                                String s = String.valueOf(d.getValue());
                                if ((s.endsWith(".cpp") || s.endsWith(".h") || s.endsWith(".c") || s.endsWith(".inl")) && s.contains("\\")) files.add(s.replace('\t', ' ').replace(',', ';'));
                                continue;
                            }
                            if (!b.isWrite()) consts.add(to);
                            else {
                                if (t.isWrite()) writes.add(to);
                                if (t.isRead() || !t.isWrite()) reads.add(to);
                            }
                        }
                    }
                    // jmp [reg] / jmp [mem] not a switch's (no cases known): a
                    // tail call through a pointer.
                    FlowType ft = i.getFlowType();
                    if (!call && ft.isJump() && ft.isComputed() && i.getFlows().length == 0 && !resolved) indirect++;
                    if (call && !resolved) {
                        // call [mem]: an import's slot if the memory is one.
                        Address[] flows = i.getFlows();
                        if (flows.length == 0) indirect++;
                    }
                }
                w.println(String.join("\t",
                    f.getEntryPoint().toString(),
                    String.valueOf(f.getBody().getNumAddresses()),
                    String.valueOf(ins),
                    f.getName(),
                    String.join(",", callees),
                    String.valueOf(indirect),
                    String.join(",", imports),
                    String.valueOf(consts.size()),
                    String.valueOf(reads.size()),
                    String.valueOf(writes.size()),
                    String.valueOf(x87),
                    String.join(",", files),
                    f.getCallingConventionName(),
                    f.isThunk() ? "1" : "0"));
            }
        }
        println("written " + out);
    }

    private boolean isImport(Address a) {
        Symbol s = currentProgram.getSymbolTable().getPrimarySymbol(a);
        return s != null && s.isExternal();
    }

    private String importName(Address a) {
        Symbol s = currentProgram.getSymbolTable().getPrimarySymbol(a);
        if (s == null) return a.toString();
        Namespace ns = s.getParentNamespace();
        return (ns != null && !ns.isGlobal() ? ns.getName() + "!" : "") + s.getName();
    }
}
