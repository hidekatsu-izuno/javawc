import java.lang.classfile.Instruction;
import java.lang.classfile.Opcode;
import java.lang.classfile.TypeKind;
import java.lang.classfile.instruction.*;

public class InstructionProbe {
    static void describe(Instruction i) {
        System.out.println(i.opcode().name() + " " + i.sizeInBytes());
    }
    static void invalid(Runnable bad) {
        try { bad.run(); System.out.println("accepted"); }
        catch (IllegalArgumentException expected) { System.out.println("invalid"); }
    }
    public static void main(String[] args) {
        for (int i : new int[]{0, 3, 4, 255, 256, 65535}) {
            LoadInstruction load = LoadInstruction.of(TypeKind.LONG, i);
            System.out.println(load.slot() + " " + load.typeKind().name());
            describe(load);
            describe(StoreInstruction.of(TypeKind.REFERENCE, i));
            IncrementInstruction inc = IncrementInstruction.of(i, -128);
            describe(inc);
            System.out.println(inc.slot() + " " + inc.constant());
        }
        describe(LoadInstruction.of(Opcode.ILOAD_W, 1));
        describe(IncrementInstruction.of(0, 128));
        describe(DiscontinuedInstruction.RetInstruction.of(256));
        describe(NopInstruction.of());
        describe(ThrowInstruction.of());
        describe(MonitorInstruction.of(Opcode.MONITORENTER));
        describe(StackInstruction.of(Opcode.DUP_X2));
        describe(ReturnInstruction.of(TypeKind.BYTE));
        System.out.println(ReturnInstruction.of(Opcode.RETURN).typeKind().name());
        System.out.println(ArrayLoadInstruction.of(Opcode.BALOAD).typeKind().name());
        System.out.println(ArrayStoreInstruction.of(Opcode.CASTORE).typeKind().name());
        System.out.println(OperatorInstruction.of(Opcode.DCMPG).typeKind().name());
        System.out.println(NewPrimitiveArrayInstruction.of(TypeKind.CHAR).typeKind().name());
        ConvertInstruction convert = ConvertInstruction.of(TypeKind.INT, TypeKind.DOUBLE);
        describe(convert);
        System.out.println(convert.fromType().name() + " " + convert.toType().name());
        System.out.println(LineNumber.of(555).line());
        invalid(() -> LoadInstruction.of(Opcode.ILOAD_1, 0));
        invalid(() -> StoreInstruction.of(TypeKind.INT, 65536));
        invalid(() -> LoadInstruction.of(Opcode.ILOAD, 256));
        invalid(() -> IncrementInstruction.of(1, 32768));
        invalid(() -> NewPrimitiveArrayInstruction.of(TypeKind.REFERENCE));
        invalid(() -> StackInstruction.of(Opcode.NOP));
        invalid(() -> ConvertInstruction.of(TypeKind.INT, TypeKind.INT));
    }
}
