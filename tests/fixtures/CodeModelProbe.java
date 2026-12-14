import java.lang.classfile.*;
import java.lang.classfile.attribute.CodeAttribute;
import java.lang.classfile.instruction.*;

public class CodeModelProbe {
    abstract static class Sample {
        abstract int absent();
        int adjust(int x) {
            if (x < 0) x += 300;
            return x * 42;
        }
        int read(int[] values) {
            try { return values[2]; }
            catch (IndexOutOfBoundsException e) { return -1; }
        }
        int choose(int x) {
            return switch (x) {
                case 0 -> 10;
                case 1 -> 20;
                case 2 -> 30;
                default -> x;
            };
        }
        int sparse(int x) {
            return switch (x) {
                case -98765 -> -1;
                case 98765 -> 1;
                default -> 0;
            };
        }
        String message() {
            return "hello";
        }
        String utf16() {
            return "\uD800";
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = Sample.class.getResourceAsStream("CodeModelProbe.bin").readAllBytes();
        for (MethodModel method : ClassFile.of().parse(bytes).methods()) {
            System.out.println(method.methodName().stringValue() + " " + method.code().isPresent());
            if (method.code().isEmpty()) continue;
            CodeModel model = method.code().orElseThrow();
            CodeAttribute code = method.findAttribute(Attributes.code()).orElseThrow();
            System.out.println((model == code) + " " + (model.parent().orElseThrow() == method));
            for (Attribute<?> attribute : code.attributes()) {
                System.out.println("attribute " + attribute.attributeName().stringValue());
            }
            byte[] raw = code.codeArray();
            raw[0] ^= 1;
            System.out.println(code.codeLength() + " " + (raw[0] != code.codeArray()[0]));
            for (CodeElement item : model.elementList()) {
                if (item instanceof Instruction instruction) System.out.println(instruction.opcode().name());
                if (item instanceof LineNumber line) System.out.println("line " + line.line());
                if (item instanceof LabelTarget target) System.out.println("label " + code.labelToBci(target.label()));
                if (item instanceof BranchInstruction branch) System.out.println("to " + code.labelToBci(branch.target()));
                if (item instanceof IncrementInstruction inc) System.out.println(inc.slot() + " " + inc.constant());
                if (item instanceof LocalVariable local) {
                    System.out.println("local " + local.slot() + " " + local.name().stringValue()
                        + " " + local.type().stringValue() + " " + code.labelToBci(local.startScope())
                        + " " + code.labelToBci(local.endScope()));
                }
                if (item instanceof ConstantInstruction constant) {
                    if (constant.constantValue() instanceof String s) System.out.println((int) s.charAt(0));
                    else System.out.println(constant.constantValue());
                }
                if (item instanceof TableSwitchInstruction table) System.out.println(table.lowValue() + " " + table.highValue() + " " + table.cases().size());
                if (item instanceof LookupSwitchInstruction lookup) System.out.println(lookup.cases().get(0).caseValue());
            }
            for (ExceptionCatch handler : model.exceptionHandlers()) {
                System.out.println("catch " + handler.catchType().orElseThrow().asInternalName()
                    + " at " + code.labelToBci(handler.handler()));
            }
        }
    }
}
