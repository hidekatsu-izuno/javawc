import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;
import java.lang.constant.ClassDesc;
import java.lang.reflect.AccessFlag;
import java.util.Arrays;

public class ClassBuildProbe {
    static final class Payload extends CustomAttribute<Payload> {
        final int value;
        Payload(Mapper mapper, int value) {
            super(mapper);
            this.value = value;
        }
    }

    static final class Mapper implements AttributeMapper<Payload> {
        ClassReader source;
        public String name() { return "Extra"; }
        public AttributeStability stability() { return AttributeStability.CP_REFS; }
        public Payload readAttribute(AttributedElement owner, ClassReader in, int pos) {
            System.out.println(in.readInt(pos - 4) + " " + in.readEntry(pos, Utf8Entry.class).stringValue());
            return new Payload(this, in.readInt(pos + 2));
        }
        public void writeAttribute(BufWriter out, Payload attr) {
            System.out.println(out.size() + " " + out.canWriteDirect(out.constantPool()));
            out.writeIndex(attr.attributeName());
            int length = out.size();
            out.writeInt(0);
            out.writeIndex(out.constantPool().utf8Entry("A\0文"));
            out.writeInt(attr.value);
            source.copyBytesTo(out, 0, 4);
            out.writeU1(255);
            out.writeU2(0xabcd);
            out.writeLong(-1234567890123L);
            out.writeFloat(-1.5f);
            out.writeDouble(0.125);
            out.writeIntBytes(3, 0x12345678);
            out.writeIndexOrZero(null);
            ConstantPoolBuilder other = ConstantPoolBuilder.of();
            out.writeIndex(other.intEntry(9));
            out.writeIndex(other.floatEntry(1.25f));
            out.writeIndex(other.doubleEntry(3.5));
            out.writeIndex(other.longEntry(42));
            out.writeFloat(Float.intBitsToFloat(0x7fc12345));
            out.writeBytes(new byte[]{4, 5, 6}, 1, 2);
            out.reserveSpace(512);
            out.writeBytes(new byte[260]);
            out.patchInt(length, 4, out.size() - length - 4);
        }
    }

    public static void main(String[] args) {
        Mapper mapper = new Mapper();
        ClassFile cf = ClassFile.of(ClassFile.AttributeMapperOption.of(n -> n.equalsString("Extra") ? mapper : null));
        byte[] empty = cf.build(ClassDesc.of("Empty"), b -> {});
        System.out.println(Arrays.toString(empty));
        mapper.source = (ClassReader) cf.parse(empty).constantPool();
        System.out.println(Arrays.toString(cf.build(ClassDesc.of("java.lang.Object"), b -> {})));
        System.out.println(Arrays.toString(cf.build(ClassDesc.of("Markers"), b -> {
            b.with(ClassFileVersion.of(52, 0));
            b.withFlags(ClassFile.ACC_PUBLIC | ClassFile.ACC_SUPER);
            b.with(Interfaces.ofSymbols(ClassDesc.of("java.io.Serializable")));
            b.with(DeprecatedAttribute.of());
            b.with(SyntheticAttribute.of());
            b.with(SourceDebugExtensionAttribute.of(new byte[]{10, 20, 30}));
        })));
        ConstantPoolBuilder pool = ConstantPoolBuilder.of();
        byte[] result = cf.build(pool.classEntry(ClassDesc.of("example.Sample")), pool, b -> {
            b.withVersion(61, 0).withFlags(AccessFlag.PUBLIC, AccessFlag.SUPER)
                .withSuperclass(ClassDesc.of("java.lang.Number"))
                .withInterfaceSymbols(ClassDesc.of("java.io.Serializable"));
            b.constantPool().longEntry(42);
            b.with(new Payload(mapper, -1));
            b.with(SourceFileAttribute.of("Old.java"));
            b.with(SourceFileAttribute.of("Sample.java"));
            b.accept(new Payload(mapper, 1234));
        });
        System.out.println(Arrays.toString(result));
        ClassModel model = cf.parse(result);
        System.out.println(model.thisClass().asInternalName() + " " + model.majorVersion());
        System.out.println(model.findAttribute(mapper).orElseThrow().value);
    }
}
