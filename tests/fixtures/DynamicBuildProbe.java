import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;
import java.lang.constant.*;
import java.util.Arrays;
import java.util.List;
import static java.lang.constant.ConstantDescs.*;

public class DynamicBuildProbe {
    static final class Extra extends CustomAttribute<Extra> {
        Extra(Mapper mapper) { super(mapper); }
    }

    static final class Mapper implements AttributeMapper<Extra> {
        public String name() { return "Late"; }
        public AttributeStability stability() { return AttributeStability.CP_REFS; }
        public Extra readAttribute(AttributedElement owner, ClassReader in, int pos) {
            var dyn = in.readEntry(pos, ConstantDynamicEntry.class);
            System.out.println("late " + dyn.name().stringValue() + " " + dyn.bootstrapMethodIndex());
            return new Extra(this);
        }
        public void writeAttribute(BufWriter out, Extra attr) {
            var foreign = ConstantPoolBuilder.of();
            var bsm = foreign.bsmEntry(BSM_CLASS_DATA, List.of());
            var dyn = foreign.constantDynamicEntry(bsm, foreign.nameAndTypeEntry("_", CD_long));
            out.writeIndex(attr.attributeName());
            out.writeInt(2);
            out.writeIndex(dyn);
        }
    }

    static ClassModel check(ClassFile cf, byte[] bytes) {
        System.out.println(Arrays.toString(bytes));
        ClassModel model = cf.parse(bytes);
        var pool = model.constantPool();
        var methods = model.findAttribute(Attributes.bootstrapMethods()).orElseThrow();
        System.out.println("table " + model.attributes().size() + " " + methods.bootstrapMethodsSize());
        for (var bsm : methods.bootstrapMethods()) {
            System.out.println(bsm.bsmIndex() + " " + bsm.bootstrapMethod().reference().name().stringValue());
            for (var arg : bsm.arguments()) {
                if (arg != pool.entryByIndex(arg.index())) throw new AssertionError();
                System.out.println("argument " + arg.tag());
            }
        }
        for (var entry : pool) {
            if (entry instanceof DynamicConstantPoolEntry d) {
                if (d.bootstrap() != pool.bootstrapMethodEntry(d.bootstrapMethodIndex())) throw new AssertionError();
                System.out.println(d.tag() + " " + d.name().stringValue() + " " + d.type().stringValue());
            }
        }
        return model;
    }

    public static void main(String[] args) {
        var mapper = new Mapper();
        var cf = ClassFile.of(ClassFile.AttributeMapperOption.of(n -> n.equalsString("Late") ? mapper : null));
        check(cf, cf.build(ClassDesc.of("LateConstant"), b -> b.with(new Extra(mapper))));
        var model = check(cf, cf.build(ClassDesc.of("Dynamic"), b -> {
            var pool = b.constantPool();
            var bsm = pool.bsmEntry(BSM_CLASS_DATA, List.of());
            pool.constantDynamicEntry(bsm, pool.nameAndTypeEntry("_", CD_long));
            pool.constantDynamicEntry(bsm, pool.nameAndTypeEntry("other", CD_int));
            var handle = ofCallsiteBootstrap(ClassDesc.of("demo.Boot"), "link", CD_CallSite, CD_String, CD_int);
            var site = DynamicCallSiteDesc.of(handle, "run", MethodTypeDesc.of(CD_void, CD_int), "tag", 7);
            pool.invokeDynamicEntry(site);
            b.with(SourceFileAttribute.of("Dynamic.java"));
        }));
        var derived = ConstantPoolBuilder.of(model);
        check(cf, cf.build(model.thisClass(), derived, b -> {
            b.constantPool().constantDynamicEntry(TRUE);
        }));
    }
}
