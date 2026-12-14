// Prints Ghidra's C for the functions at the addresses given (hex, the
// script's arguments): `decompile.sh <dll> <addr>...`. The software floats'
// functions get their parameters first (nothing's saved): without them their
// callers show no arguments.
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.data.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.SourceType;

public class Decompile extends GhidraScript {
    private void is(String name, DataType returns, DataType... takes) throws Exception {
        for (Function f : getGlobalFunctions(name)) {
            java.util.List<Variable> all = new java.util.ArrayList<>();
            for (int i = 0; i < takes.length; i++)
                all.add(new ParameterImpl("abc".substring(i, i + 1), takes[i], currentProgram));
            f.setNoReturn(false);
            f.updateFunction("__fastcall", new ReturnParameterImpl(returns, currentProgram), all,
                Function.FunctionUpdateType.DYNAMIC_STORAGE_FORMAL_PARAMS, true, SourceType.USER_DEFINED);
        }
    }

    private void floats() throws Exception {
        DataType f = new PointerDataType(FloatDataType.dataType), i = IntegerDataType.dataType;
        for (String n : new String[] {"Add", "Sub", "Mul", "Div"}) is("SoftFloat_" + n, f, f, f, f);
        for (String n : new String[] {"Floor", "Ceil", "Trunc", "Frac", "Round", "Reciprocal", "Sqrt", "InvSqrt", "Sin", "Cos"}) is("SoftFloat_" + n, f, f, f);
        for (String n : new String[] {"ToInt", "ToIntSaturated"}) is("SoftFloat_" + n, i, f);
        is("SoftFloat_FromInt", f, f, i);
    }

    @Override
    public void run() throws Exception {
        floats();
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
