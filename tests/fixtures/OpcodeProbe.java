import java.lang.classfile.Opcode;
import java.lang.classfile.TypeKind;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;

public class OpcodeProbe {
    public static void main(String[] args) {
        for (Opcode op : Opcode.values()) {
            System.out.println(op.name() + " " + op.bytecode() + " " + op.sizeIfFixed() + " " +
                op.kind().name() + " " + op.isWide() + " " + (Opcode.valueOf(op.name()) == op));
        }
        for (Opcode.Kind k : Opcode.Kind.values()) {
            System.out.println(k.name() + " " + (k == Opcode.Kind.valueOf(k.name())));
        }
        for (TypeKind t : TypeKind.values()) {
            ClassDesc upper = t.upperBound();
            int code = t.newarrayCode();
            System.out.println(t.name() + " " + t.slotSize() + " " + t.asLoadable().name() + " " +
                upper.descriptorString() + " " + code + " " + (TypeKind.from(upper) == t) + " " +
                (TypeKind.valueOf(t.name()) == t) + " " + (code < 0 || TypeKind.fromNewarrayCode(code) == t));
        }
        System.out.println(TypeKind.INT.upperBound() == ConstantDescs.CD_int);
        System.out.println(TypeKind.REFERENCE.upperBound() == ConstantDescs.CD_Object);
        System.out.println(TypeKind.from(void.class).name());
        System.out.println(TypeKind.from(int[][].class).name());
        System.out.println(TypeKind.fromDescriptor(new StringBuilder("Ljava/lang/String;")).name());
        System.out.println(TypeKind.fromDescriptor("IX").name());
        for (String d : new String[] {"", "Q", "(I)V", "[I", "V"}) {
            try { System.out.println(TypeKind.fromDescriptor(d).name()); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        try { TypeKind.fromNewarrayCode(12); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { TypeKind.fromDescriptor(null); }
        catch (NullPointerException e) { System.out.println("null descriptor"); }
    }
}
