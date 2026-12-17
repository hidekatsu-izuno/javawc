import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.ClassEntry;
import java.lang.constant.ClassDesc;
import java.util.List;
import static java.lang.constant.ConstantDescs.*;

public class ClassAttributeProbe {
    sealed interface Parent permits Child {
        void run() throws java.io.IOException, ReflectiveOperationException;
    }
    final static class Child implements Parent {
        public void run() {}
    }

    static void show(List<ClassEntry> entries) {
        for (ClassEntry entry : entries) System.out.println(entry.asInternalName());
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ClassFile.class.getField("MAGIC_NUMBER").getInt(null));
        System.out.println(ClassFile.class.getField("JAVA_25_VERSION").getInt(null));
        System.out.println(AnnotationValue.class.getField("TAG_ARRAY").getInt(null));
        System.out.println(Attributes.class.getField("NAME_NEST_HOST").get(null));
        var model = ClassFile.of().parse(ClassAttributeProbe.class.getResourceAsStream("/parent.bin").readAllBytes());
        System.out.println(model.findAttribute(Attributes.nestHost()).orElseThrow().nestHost().asInternalName());
        show(model.findAttribute(Attributes.permittedSubclasses()).orElseThrow().permittedSubclasses());
        show(model.methods().get(0).findAttribute(Attributes.exceptions()).orElseThrow().exceptions());
        var outer = ClassFile.of().parse(ClassAttributeProbe.class.getResourceAsStream("/outer.bin").readAllBytes());
        show(outer.findAttribute(Attributes.nestMembers()).orElseThrow().nestMembers());
        var sig = SignatureAttribute.of(Signature.parseFrom("[Ljava/util/List<Ljava/lang/String;>;"));
        System.out.println(sig.asTypeSignature().signatureString());
        var source = SourceFileAttribute.of("Test.java");
        System.out.println(SourceFileAttribute.of(source.sourceFile()).sourceFile().stringValue());
        System.out.println(DeprecatedAttribute.of().attributeName().stringValue());
        System.out.println(SyntheticAttribute.of().attributeMapper().name());
        ClassDesc[] names = { CD_Object, CD_String };
        var members = NestMembersAttribute.ofSymbols(names);
        names[0] = CD_Long;
        show(members.nestMembers());
        show(NestMembersAttribute.of(members.nestMembers()).nestMembers());
        show(PermittedSubclassesAttribute.ofSymbols(List.of(CD_String)).permittedSubclasses());
        var one = NestHostAttribute.of(CD_String).nestHost();
        show(ExceptionsAttribute.of(one).exceptions());
        System.out.println(ModuleMainClassAttribute.of(one).mainClass().asInternalName());
        try { members.nestMembers().clear(); }
        catch (UnsupportedOperationException e) { System.out.println("immutable"); }
    }
}
