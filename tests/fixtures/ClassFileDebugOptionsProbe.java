import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.instruction.*;
import java.util.List;
import static java.lang.classfile.ClassFile.DebugElementsOption.*;
import static java.lang.classfile.ClassFile.LineNumbersOption.*;

public class ClassFileDebugOptionsProbe {
    static class Sample {
        int size(List<String> input) {
            List<String> names = input;
            return names.size();
        }
    }

    static void inspect(String label, ClassFile context, byte[] bytes) {
        for (MethodModel method : context.parse(bytes).methods()) {
            if (!method.methodName().equalsString("size")) continue;
            CodeModel code = method.code().orElseThrow();
            for (Attribute<?> attribute : code.attributes()) {
                if (attribute instanceof LineNumberTableAttribute table) {
                    for (LineNumberInfo line : table.lineNumbers())
                        System.out.println("line " + line.startPc() + " " + line.lineNumber());
                } else if (attribute instanceof LocalVariableTableAttribute table) {
                    for (LocalVariableInfo local : LocalVariableTableAttribute.of(table.localVariables()).localVariables())
                        System.out.println("local " + local.startPc() + " " + local.length() + " "
                                + local.slot() + " " + local.name().stringValue() + " "
                                + local.type().stringValue() + " " + local.typeSymbol().descriptorString());
                } else if (attribute instanceof LocalVariableTypeTableAttribute table) {
                    for (LocalVariableTypeInfo local : LocalVariableTypeTableAttribute.of(table.localVariableTypes()).localVariableTypes())
                        System.out.println("generic " + local.startPc() + " " + local.length() + " "
                                + local.slot() + " " + local.name().stringValue() + " " + local.signature().stringValue());
                }
            }
            int lines = 0, locals = 0, generic = 0, instructions = 0;
            for (CodeElement element : code.elementList()) {
                if (element instanceof LineNumber) lines++;
                if (element instanceof LocalVariable) locals++;
                if (element instanceof LocalVariableType) generic++;
                if (element instanceof Instruction) instructions++;
            }
            System.out.println(label + " " + lines + "/" + locals + "/" + generic
                    + "/" + instructions + "/" + code.attributes().size());
            return;
        }
        throw new AssertionError("sample method missing");
    }

    public static void main(String[] args) throws Exception {
        var entries = new java.util.ArrayList<LineNumberInfo>();
        entries.add(LineNumberInfo.of(4, 37));
        var lines = LineNumberTableAttribute.of(entries).lineNumbers();
        entries.clear();
        System.out.println(lines.get(0).startPc() + " " + lines.get(0).lineNumber());
        try { lines.clear(); } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        byte[] bytes = ClassFileDebugOptionsProbe.class.getResourceAsStream("debug.bin").readAllBytes();
        ClassFile.Option[] options = {DROP_DEBUG};
        ClassFile noDebug = ClassFile.of(options);
        options[0] = PASS_DEBUG;
        ClassFile both = noDebug.withOptions(DROP_LINE_NUMBERS);
        inspect("default", ClassFile.of(), bytes);
        inspect("inherited", both, bytes);
        inspect("parent", noDebug, bytes);
        inspect("restore", both.withOptions(PASS_DEBUG), bytes);
        inspect("empty", both.withOptions(), bytes);
        inspect("last", both.withOptions(PASS_DEBUG, DROP_DEBUG, PASS_LINE_NUMBERS), bytes);
        inspect("all", both.withOptions(PASS_DEBUG, PASS_LINE_NUMBERS), bytes);
        inspect("default-again", ClassFile.of(), bytes);
    }
}
