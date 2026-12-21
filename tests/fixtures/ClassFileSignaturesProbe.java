import java.lang.classfile.ClassSignature;
import java.lang.classfile.MethodSignature;
import java.lang.classfile.Signature;
import java.lang.classfile.attribute.SignatureAttribute;
import java.lang.constant.MethodTypeDesc;
import java.util.List;

public class ClassFileSignaturesProbe {
    public static void main(String[] args) {
        var cls = ClassSignature.parseFrom("<T:Ljava/lang/Number;U::Ljava/lang/Runnable;>"
                + "Ljava/util/ArrayList<TT;>;Ljava/io/Serializable;");
        var first = cls.typeParameters().get(0);
        var second = cls.typeParameters().get(1);
        System.out.println(first.identifier());
        System.out.println(first.classBound().get().signatureString());
        System.out.println(second.classBound().isEmpty());
        System.out.println(second.interfaceBounds().get(0).signatureString());
        var copy = ClassSignature.of(List.of(
                Signature.TypeParam.of(first.identifier(), first.classBound().get()),
                Signature.TypeParam.of(second.identifier(), second.classBound(), second.interfaceBounds().get(0))),
                cls.superclassSignature(), cls.superinterfaceSignatures().get(0));
        System.out.println(copy.signatureString());
        System.out.println(SignatureAttribute.of(copy).asClassSignature().equals(cls));
        System.out.println(ClassSignature.of(cls.superclassSignature()).signatureString());
        var method = MethodSignature.parseFrom("<E:Ljava/lang/Exception;>([TT;I)Ljava/util/List<+TT;>;^TE;^Ljava/io/IOException;");
        System.out.println(method.arguments().get(0).signatureString());
        System.out.println(method.result().signatureString());
        System.out.println(method.throwableSignatures().get(1).signatureString());
        var rebuilt = MethodSignature.of(method.typeParameters(), method.throwableSignatures(),
                method.result(), method.arguments().get(0), method.arguments().get(1));
        System.out.println(SignatureAttribute.of(rebuilt).asMethodSignature().signatureString());
        System.out.println(MethodSignature.of(Signature.parseFrom("V"), Signature.parseFrom("I")).signatureString());
        System.out.println(MethodSignature.of(MethodTypeDesc.ofDescriptor("(DLjava/lang/String;)I")).signatureString());
        try {
            method.arguments().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
    }
}
