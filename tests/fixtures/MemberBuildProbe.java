import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;
import java.lang.constant.*;
import java.lang.reflect.AccessFlag;
import java.util.Arrays;
import static java.lang.classfile.ClassFile.*;

public class MemberBuildProbe {
    static final int CONSTANT = ACC_PUBLIC | ACC_STATIC | ACC_FINAL;

    public static void main(String[] args) {
        ClassFile cf = ClassFile.of();
        byte[] bytes = cf.build(ClassDesc.of("example.Fields"), b -> {
            b.withFlags(ACC_PUBLIC | ACC_SUPER | ACC_ABSTRACT);
            var pool = b.constantPool();
            b.withField("id", ClassDesc.ofDescriptor("J"), ACC_PROTECTED);
            b.withField("answer", ClassDesc.ofDescriptor("I"), f -> {
                if (f.constantPool() != pool) throw new AssertionError();
                f.withFlags(AccessFlag.PUBLIC, AccessFlag.STATIC, AccessFlag.FINAL);
                f.with(ConstantValueAttribute.of(pool.intEntry(42)));
                f.with(DeprecatedAttribute.of());
            });
            ConstantPoolBuilder other = ConstantPoolBuilder.of();
            b.withField(other.utf8Entry("label"), other.utf8Entry("Ljava/lang/String;"), f -> {
                f.withFlags(CONSTANT);
                f.with(ConstantValueAttribute.of(other.stringEntry(other.utf8Entry("abc"))));
            });
            b.withField(pool.utf8Entry("enabled"), pool.utf8Entry("Z"), ACC_PRIVATE);
            b.withField("count", ClassDesc.ofDescriptor("J"), f -> {
                f.withFlags(CONSTANT);
                f.with(ConstantValueAttribute.of(8589934593L));
            });
            b.withField("text", ClassDesc.of("java.lang.String"), f -> {
                f.withFlags(CONSTANT);
                var value = ConstantValueAttribute.of("abc");
                if (value.constant().constantPool() == null) throw new AssertionError();
                f.with(value);
            });
            b.withMethod("read", MethodTypeDesc.ofDescriptor("()I"), ACC_ABSTRACT, m -> {
                m.withFlags(AccessFlag.PUBLIC, AccessFlag.ABSTRACT);
                m.with(ExceptionsAttribute.ofSymbols(ClassDesc.of("java.io.IOException"),
                        ClassDesc.of("java.lang.InterruptedException")));
                m.with(DeprecatedAttribute.of());
            });
            b.withMethod(pool.utf8Entry("init"), pool.utf8Entry("()V"), ACC_STATIC, m -> {
                if (m.constantPool() != pool) throw new AssertionError();
                try {
                    m.withFlags(ACC_NATIVE);
                    throw new AssertionError();
                } catch (IllegalArgumentException expected) {
                    m.withFlags(ACC_NATIVE | ACC_STATIC | ACC_PRIVATE);
                }
            });
            b.with(NestMembersAttribute.ofSymbols(ClassDesc.of("example.Fields$Child")));
            b.with(PermittedSubclassesAttribute.ofSymbols(ClassDesc.of("example.Fields$Child")));
            b.with(SourceFileAttribute.of("Fields.java"));
        });
        System.out.println(Arrays.toString(bytes));
        System.out.println(Arrays.toString(cf.build(ClassDesc.of("example.Fields$Child"), b -> {
            b.withSuperclass(ClassDesc.of("example.Fields"));
            b.with(NestHostAttribute.of(ClassDesc.of("example.Fields")));
        })));
        ClassModel model = cf.parse(bytes);
        for (FieldModel f : model.fields()) {
            System.out.println(f.fieldName().stringValue() + " " + f.fieldType().stringValue()
                    + " " + f.flags().flagsMask() + " " + f.attributes().size());
            var attribute = f.findAttribute(Attributes.constantValue());
            if (attribute.isPresent()) System.out.println(attribute.get().constant().constantValue());
        }
        for (MethodModel m : model.methods()) {
            System.out.println(m.methodName().stringValue() + " " + m.methodType().stringValue()
                    + " " + m.flags().flagsMask() + " " + m.attributes().size());
        }
    }
}
