import java.lang.classfile.*;
import java.lang.classfile.TypeAnnotation.*;
import java.lang.classfile.attribute.*;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.List;
import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.*;

public class CodeTypeBuildProbe {
    static TypeAnnotation at(TargetInfo target, int value) {
        return TypeAnnotation.of(target, List.of(),
                Annotation.of(ClassDesc.of("Marker"), AnnotationElement.ofInt("value", value)));
    }

    static byte[] generate(ClassFile cf) {
        return cf.build(ClassDesc.of("TypeSites"), b -> {
            b.withMethodBody("test", MethodTypeDesc.of(CD_int, CD_Object), ACC_PUBLIC | ACC_STATIC, c -> {
                var cast = c.newLabel();
                var test = c.newLabel();
                var end = c.newLabel();
                var handler = c.newLabel();
                var ranges = List.of(LocalVarTargetInfo.of(c.startLabel(), test, 0),
                        LocalVarTargetInfo.of(test, c.endLabel(), 0));
                c.with(RuntimeInvisibleTypeAnnotationsAttribute.of(
                        at(TargetInfo.ofResourceVariable(ranges), 1)));
                c.with(RuntimeVisibleTypeAnnotationsAttribute.of(
                        at(TargetInfo.ofLocalVariable(ranges), 2),
                        at(TargetInfo.ofCastExpr(cast, 0), 3),
                        at(TargetInfo.ofInstanceofExpr(test), 4),
                        at(TargetInfo.ofExceptionParameter(0), 5)));
                c.exceptionCatch(c.startLabel(), end, handler, ClassDesc.of("java.lang.ClassCastException"));
                c.aload(0).labelBinding(cast).checkcast(CD_String)
                        .labelBinding(test).instanceOf(CD_String).labelBinding(end).ireturn();
                c.labelBinding(handler).pop().iconst_m1().ireturn();
            });
            b.withMethodBody("main", MethodTypeDesc.of(CD_void, CD_String.arrayType()),
                    ACC_PUBLIC | ACC_STATIC, c -> c.return_());
        });
    }

    public static void main(String[] args) throws Exception {
        var cf = ClassFile.of();
        var root = Path.of(args[0]);
        var bytes = generate(cf);
        Files.write(root.resolve("TypeSites.class"), bytes);
        var model = cf.parse(bytes);
        for (boolean rebuild : new boolean[]{false, true}) {
            var rewrite = ClassTransform.transformingMethodBodies(
                    m -> m.methodName().equalsString("test"),
                    (builder, element) -> {
                        if (element instanceof java.lang.classfile.instruction.LoadInstruction)
                            builder.nop();
                        if (rebuild && element instanceof RuntimeVisibleTypeAnnotationsAttribute v)
                            builder.with(RuntimeVisibleTypeAnnotationsAttribute.of(v.annotations()));
                        else if (rebuild && element instanceof RuntimeInvisibleTypeAnnotationsAttribute h)
                            builder.with(RuntimeInvisibleTypeAnnotationsAttribute.of(h.annotations()));
                        else
                            builder.with(element);
                    });
            var transformed = cf.transformClass(model, rewrite);
            Files.write(root.resolve(rebuild ? "shifted.class" : "shared.class"), transformed);
            var code = (CodeAttribute) cf.parse(transformed).methods().get(0).code().orElseThrow();
            var annotations = code.findAttribute(Attributes.runtimeVisibleTypeAnnotations()).orElseThrow();
            var cast = (TypeArgumentTarget) annotations.annotations().get(1).targetInfo();
            var test = (OffsetTarget) annotations.annotations().get(2).targetInfo();
            int delta = rebuild ? 1 : 0;
            if (code.labelToBci(cast.target()) != 1 + delta || code.labelToBci(test.target()) != 4 + delta)
                throw new AssertionError();
        }
    }
}
