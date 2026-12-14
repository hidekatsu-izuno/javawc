import java.lang.classfile.Signature;
import java.lang.classfile.Signature.ClassTypeSig;
import java.lang.classfile.Signature.TypeArg;

public class SignatureArgumentProbe {
    public static void main(String[] args) {
        ClassTypeSig nested = (ClassTypeSig)Signature.parseFrom(
                "Lpkg/Outer<TT;>.Inner<+Ljava/lang/Number;-TT;*[I>;");
        System.out.println(nested.className());
        System.out.println(nested.classDesc().descriptorString());
        System.out.println(nested.outerType().orElseThrow().signatureString());
        for (TypeArg arg : nested.typeArgs()) {
            if (arg instanceof TypeArg.Bounded bounded) {
                System.out.println(bounded.wildcardIndicator());
                System.out.println(bounded.boundType().signatureString());
            } else {
                System.out.println("unbounded");
            }
        }
        ClassTypeSig map = (ClassTypeSig)Signature.parseFrom(
                "Ljava/util/Map<Ljava/lang/String;Ljava/util/List<TT;>;>;");
        System.out.println(map.classDesc().descriptorString());
        System.out.println(map.typeArgs().size());
        System.out.println(TypeArg.superOf(map).wildcardIndicator());
        ClassTypeSig made = ClassTypeSig.of("java.util.Map", TypeArg.unbounded(), TypeArg.extendsOf(map));
        System.out.println(made.signatureString());
        try { Signature.parseFrom("[X"); } catch (IllegalArgumentException expected) { System.out.println("invalid"); }
    }
}
