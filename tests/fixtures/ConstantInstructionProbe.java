import java.lang.classfile.*;
import java.lang.classfile.instruction.ConstantInstruction;
import java.lang.constant.*;
import java.lang.invoke.MethodHandles;

public class ConstantInstructionProbe {
    static class Literals {
        static String text() { return "test"; }
        static int integer() { return 123456; }
        static long large() { return 3456789012L; }
        static float single() { return 1.25f; }
        static double decimal() { return -3.5d; }
    }

    public static void main(String[] args) throws Exception {
        for (int i = 1; i <= 15; i++) {
            var ins = ConstantInstruction.ofIntrinsic(Opcode.values()[i]);
            ConstantDesc value = ins.constantValue();
            System.out.println(ins.opcode().name() + " " + ins.typeKind().name() + " " + value);
        }
        var nullValue = ConstantInstruction.ofIntrinsic(Opcode.ACONST_NULL).constantValue();
        System.out.println(nullValue == ConstantDescs.NULL);
        DynamicConstantDesc<?> dc = (DynamicConstantDesc<?>) nullValue;
        System.out.println(dc.constantName() + " " + dc.constantType().descriptorString());
        System.out.println(dc.bootstrapArgs().length + " " + dc.bootstrapArgsList().size());
        System.out.println(dc.bootstrapMethod() == ConstantDescs.BSM_NULL_CONSTANT);
        System.out.println(dc.bootstrapMethod().methodName());
        System.out.println(dc.bootstrapMethod().owner().descriptorString());
        System.out.println(dc.bootstrapMethod().lookupDescriptor());
        System.out.println(dc.resolveConstantDesc(MethodHandles.lookup()) == null);
        var small = ConstantInstruction.ofArgument(Opcode.BIPUSH, -127);
        var medium = ConstantInstruction.ofArgument(Opcode.SIPUSH, 32567);
        System.out.println(small.constantValue().intValue() + " " + medium.constantValue().intValue());
        System.out.println(((ConstantInstruction) medium).constantValue());
        byte[] bytes = Literals.class.getResourceAsStream("ConstantInstructionProbe.bin").readAllBytes();
        for (var method : ClassFile.of().parse(bytes).methods()) {
            for (var element : method.code().orElseThrow().elementList()) {
                if (element instanceof ConstantInstruction.LoadConstantInstruction load) {
                    var copy = ConstantInstruction.ofLoad(load.opcode(), load.constantEntry());
                    System.out.println(copy.opcode().name() + " " + copy.typeKind().name() + " " + copy.constantValue());
                }
            }
        }
    }
}
