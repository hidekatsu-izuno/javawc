import java.lang.classfile.*;
import java.lang.classfile.instruction.*;
import java.lang.constant.ClassDesc;

public class InstructionMemberProbe {
    interface Wide {
        int count(long a, double b, long[] c);
    }
    static class Sample {
        static long number;
        int apply(Wide receiver, long[] values) {
            return receiver.count(number, 2.0, values) + Math.abs(values.length);
        }
        String label(int value) {
            return "count=" + value;
        }
    }
    public static void main(String[] args) throws Exception {
        byte[] bytes = Sample.class.getResourceAsStream("InstructionMemberProbe.bin").readAllBytes();
        ClassModel model = ClassFile.of().parse(bytes);
        for (MethodModel method : model.methods()) {
            if (method.methodName().equalsString("<init>")) continue;
            for (CodeElement element : method.code().orElseThrow().elementList()) {
                if (element instanceof FieldInstruction field) {
                    System.out.println(field.owner().asInternalName());
                    System.out.println(field.name().stringValue());
                    System.out.println(field.typeSymbol().descriptorString());
                    FieldInstruction copy = FieldInstruction.of(field.opcode(), field.owner(),
                            field.field().nameAndType());
                    System.out.println(copy.type().stringValue());
                } else if (element instanceof InvokeInstruction call) {
                    System.out.println(call.owner().asInternalName());
                    System.out.println(call.name().stringValue());
                    System.out.println(call.typeSymbol().descriptorString());
                    System.out.println(call.isInterface());
                    System.out.println(call.count());
                    InvokeInstruction copy = InvokeInstruction.of(call.opcode(), call.owner(),
                            call.name(), call.type(), call.isInterface());
                    System.out.println(copy.count());
                } else if (element instanceof InvokeDynamicInstruction dynamic) {
                    System.out.println(dynamic.name().stringValue());
                    System.out.println(dynamic.typeSymbol().descriptorString());
                    System.out.println(dynamic.invokedynamic().bootstrapMethodIndex());
                }
            }
        }
        System.out.println(Signature.of(ClassDesc.ofDescriptor("[[I")).signatureString());
        Signature.ArrayTypeSig signature = Signature.ArrayTypeSig.of(2, Signature.TypeVarSig.of("T"));
        System.out.println(signature.signatureString());
        System.out.println(signature.componentSignature().signatureString());
    }
}
