import java.lang.classfile.*;
import java.lang.constant.*;
import java.util.Arrays;
import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.*;

public class ClassTransformProbe {
    static int started, ended, constructed;
    static String order = "";
    static class Trace implements ClassTransform {
        final String name;
        Trace(String name) { this.name = name; order += name; }
        public void atStart(ClassBuilder b) { order += "+" + name; }
        public void accept(ClassBuilder b, ClassElement e) { b.with(e); }
        public void atEnd(ClassBuilder b) { order += "-" + name; }
    }
    static class Copy implements ClassTransform {
        public void atStart(ClassBuilder b) { started++; }
        public void accept(ClassBuilder b, ClassElement e) {
            if (e instanceof MethodModel m) {
                b.transformMethod(m, MethodTransform.ACCEPT_ALL);
            } else if (e instanceof FieldModel f) {
                b.transformField(f, (fb, fe) -> fb.with(fe));
            } else b.with(e);
        }
        public void atEnd(ClassBuilder b) { ended++; }
    }

    public static void main(String[] args) throws Exception {
        var cf = ClassFile.of();
        var original = cf.parse(ClassTransformProbe.class.getResourceAsStream("/input.bin").readAllBytes());
        var model = cf.parse(cf.transformClass(original, ClassTransform.ACCEPT_ALL));
        System.out.println(model.fields().size());
        var copy = ClassTransform.ofStateful(() -> {
            constructed++;
            return new Copy();
        });
        cf.transformClass(original, copy);
        model = cf.parse(cf.transformClass(model, model.thisClass(), copy));
        System.out.println(constructed + "/" + started + "/" + ended);
        var trace = ClassTransform.ofStateful(() -> new Trace("A"))
            .andThen(ClassTransform.ofStateful(() -> new Trace("B")));
        try {
            trace.andThen(null);
            throw new AssertionError("missing null check");
        } catch (NullPointerException expected) {}
        cf.transformClass(model, trace);
        if (!order.equals("BA+B+A-A-B")) throw new AssertionError(order);
        order = "";
        model = cf.parse(cf.transformClass(model, trace.andThen(ClassTransform.dropping(e ->
            e instanceof FieldModel f && f.fieldName().equalsString("DROP")))));
        System.out.println(order);
        System.out.println(model.fields().size());
        CodeTransform replace = (b, e) -> {
            if (e instanceof Instruction i && i.opcode() == Opcode.ICONST_2) {
                b.sipush(300);
            } else b.with(e);
        };
        CodeTransform intercept = (b, e) -> {
            if (e instanceof Instruction i && i.opcode() == Opcode.SIPUSH) b.bipush(37);
            else b.with(e);
        };
        var rewrite = ClassTransform.transformingMethodBodies(
            m -> m.methodName().equalsString("choose"), replace.andThen(intercept));
        cf.transformClass(model, rewrite);
        model = cf.parse(cf.transformClass(model, rewrite));
        model = cf.parse(cf.transformClass(model, ClassTransform.transformingMethods(
            m -> m.methodName().equalsString("arithmetic") || m.methodName().equalsString("divide"),
            MethodTransform.ACCEPT_ALL.andThen(MethodTransform.transformingCode(CodeTransform.ACCEPT_ALL)))));
        model = cf.parse(cf.transformClass(model,
            ClassTransform.transformingFields(FieldTransform.ACCEPT_ALL.andThen(FieldTransform.ACCEPT_ALL))));
        ClassFileTransform<ClassTransform, ClassElement, ClassBuilder> add = ClassTransform.endHandler(b -> {
            b.withField("temporary", CD_int, ACC_PUBLIC);
            b.withField("permanent", CD_int, ACC_PUBLIC | ACC_STATIC);
            b.withMethodBody("temporaryMethod", MethodTypeDesc.of(CD_void),
                ACC_PUBLIC | ACC_STATIC, c -> c.return_());
            b.withMethodBody("added", MethodTypeDesc.of(CD_int), ACC_PUBLIC | ACC_STATIC, c -> {
                c.transforming(replace.andThen(intercept), t -> t.iconst_2().iconst_5().iadd());
                c.ireturn();
            });
        });
        var filter = ClassTransform.dropping(e ->
            e instanceof FieldModel f && f.fieldName().equalsString("temporary")
            || e instanceof MethodModel m && m.methodName().equalsString("temporaryMethod"));
        ClassTransform checkMembers = (b, e) -> {
            if (e instanceof FieldModel f && f.fieldName().equalsString("permanent")) {
                if (f.flags().flagsMask() != (ACC_PUBLIC | ACC_STATIC) || f.parent().isPresent()
                        || !f.fieldTypeSymbol().equals(CD_int)) throw new AssertionError();
            }
            b.with(e);
        };
        byte[] result = cf.transformClass(model, ClassDesc.of("Transformed"),
            add.andThen(filter.andThen(checkMembers)));
        var generated = cf.parse(result);
        if (generated.fields().size() != 2 || generated.methods().size() != model.methods().size() + 1)
            throw new AssertionError("downstream filter did not see newly generated members");
        System.out.println(cf.verify(result).size());
        System.out.println(Arrays.toString(result));
    }
}
