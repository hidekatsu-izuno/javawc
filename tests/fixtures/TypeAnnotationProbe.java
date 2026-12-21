import java.lang.annotation.*;
import java.lang.classfile.*;
import java.lang.classfile.TypeAnnotation.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.instruction.LabelTarget;
import java.util.List;

public class TypeAnnotationProbe {
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @Retention(RetentionPolicy.RUNTIME)
    @interface A { int value(); }
    @Target(ElementType.TYPE_USE)
    @interface B {}

    static class Sample<@A(1) T extends @A(2) Number> extends @A(3) Object {
        List<@B ? extends @A(4) String @A(5) []> field;
        @A(6) String @B [] other;
        <@A(7) U extends @A(8) Object> @A(9) String test(@A(10) Sample<T> this,
                @A(11) Object arg) throws @A(12) Exception {
            try {
                @A(13) String s = (@A(14) String) arg;
                if (arg instanceof @B String) return new @A(15) String(s);
                return null;
            } catch (@A(16) ClassCastException ex) {
                return null;
            }
        }
    }

    static int bci(CodeAttribute code, Label label) {
        for (var e : code) if (e instanceof LabelTarget t && t.label() == label)
            return code.labelToBci(label);
        throw new AssertionError("unbound label");
    }

    static void show(TypeAnnotation a, CodeAttribute code) {
        var t = a.targetInfo();
        System.out.println(t.targetType().name() + " " + t.targetType().targetTypeValue() + " " + t.size());
        if (t instanceof TypeParameterTarget v) System.out.println(v.typeParameterIndex());
        if (t instanceof TypeParameterBoundTarget v)
            System.out.println(v.typeParameterIndex() + " " + v.boundIndex());
        if (t instanceof SupertypeTarget v) System.out.println(v.supertypeIndex());
        if (t instanceof FormalParameterTarget v) System.out.println(v.formalParameterIndex());
        if (t instanceof ThrowsTarget v) System.out.println(v.throwsTargetIndex());
        if (t instanceof CatchTarget v) System.out.println(v.exceptionTableIndex());
        if (t instanceof OffsetTarget v) System.out.println(bci(code, v.target()));
        if (t instanceof TypeArgumentTarget v)
            System.out.println(bci(code, v.target()) + " " + v.typeArgumentIndex());
        if (t instanceof LocalVarTarget v) {
            for (var part : v.table()) {
                var copy = LocalVarTargetInfo.of(part.startLabel(), part.endLabel(), part.index());
                System.out.println(bci(code, copy.startLabel()) + " " + bci(code, copy.endLabel()) + " " + copy.index());
            }
            System.out.println(TargetInfo.ofLocalVariable(v.table()).size());
        }
        for (var p : a.targetPath()) {
            System.out.println(p.typePathKind().name() + " " + p.typeArgumentIndex());
            if (p.typePathKind() == TypePathComponent.Kind.ARRAY && p != TypePathComponent.ARRAY)
                throw new AssertionError();
        }
        System.out.println(a.annotation().className().stringValue());
        for (var e : a.annotation().elements())
            System.out.println(((AnnotationValue.OfInt)e.value()).intValue());
        var copy = TypeAnnotation.of(t, a.targetPath(), a.annotation());
        if (copy.annotation() != a.annotation() || copy.targetInfo() != t) throw new AssertionError();
    }

    static void inspect(AttributedElement owner) {
        CodeAttribute code = owner instanceof CodeAttribute c ? c : null;
        if (code != null) {
            for (var element : code) {
                if (element instanceof RuntimeVisibleTypeAnnotationsAttribute a) {
                    if (a != code.findAttribute(Attributes.runtimeVisibleTypeAnnotations()).orElseThrow())
                        throw new AssertionError();
                    System.out.println("visible " + a.annotations().size());
                }
                if (element instanceof RuntimeInvisibleTypeAnnotationsAttribute a) {
                    if (a != code.findAttribute(Attributes.runtimeInvisibleTypeAnnotations()).orElseThrow())
                        throw new AssertionError();
                    System.out.println("invisible " + a.annotations().size());
                }
            }
        }
        for (var a : owner.attributes()) {
            if (a instanceof RuntimeVisibleTypeAnnotationsAttribute v) {
                var copy = RuntimeVisibleTypeAnnotationsAttribute.of(v.annotations());
                for (var item : copy.annotations())
                    show(RuntimeVisibleTypeAnnotationsAttribute.of(item).annotations().get(0), code);
            }
            if (a instanceof RuntimeInvisibleTypeAnnotationsAttribute v) {
                var copy = RuntimeInvisibleTypeAnnotationsAttribute.of(v.annotations());
                for (var item : copy.annotations())
                    show(RuntimeInvisibleTypeAnnotationsAttribute.of(item).annotations().get(0), code);
            }
            if (a instanceof CodeAttribute body) inspect(body);
        }
    }

    public static void main(String[] args) throws Exception {
        var bytes = TypeAnnotationProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        var model = ClassFile.of().parse(bytes);
        inspect(model);
        for (var f : model.fields()) inspect(f);
        for (var m : model.methods()) inspect(m);
        var stripped = ClassFile.of(ClassFile.DebugElementsOption.DROP_DEBUG).parse(bytes);
        for (var m : stripped.methods()) inspect(m);
        System.out.println(TargetInfo.ofMethodTypeParameterBound(1, 2).boundIndex());
        System.out.println(TargetInfo.ofTypeParameter(TargetType.CLASS_TYPE_PARAMETER, 3).typeParameterIndex());
        System.out.println(TargetInfo.ofField().targetType().name());
        System.out.println(TypePathComponent.of(TypePathComponent.Kind.WILDCARD, 9) == TypePathComponent.WILDCARD);
        try {
            TargetInfo.of(TargetType.CAST);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid target");
        }
    }
}
