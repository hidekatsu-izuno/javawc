import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.List;
import static java.lang.classfile.ClassFile.*;

public class AnnotationBuildProbe {
    public enum Kind { ONE, TWO }
    public @interface Child { String value(); }
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Mark {
        boolean z(); byte b(); short s(); int i(); long l(); char c();
        double d(); float f(); String text(); Class<?> type(); Kind kind();
        Child nested(); Child[] children(); int[] empty();
    }
    public @interface Hidden {}
    @java.lang.annotation.Target(java.lang.annotation.ElementType.TYPE_USE)
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Use {}
    record Sample(@Hidden @Mark(z=true, b=-2, s=300, i=42, l=4000000000L, c='字',
            d=2.5, f=-3.25f, text="日本語", type=String[].class, kind=Kind.TWO,
            nested=@Child("inner"), children={@Child("a"), @Child("b")}, empty={}) @Use int x, List<@Use String> names) {}

    public static void main(String[] args) throws Exception {
        var root = Path.of(args[0]);
        var cf = ClassFile.of();
        var types = cf.parse(AnnotationBuildProbe.class.getResourceAsStream("types.bin").readAllBytes());
        var method = types.methods().get(1);
        var field = types.fields().get(0);
        var typed = cf.build(ClassDesc.of("Typed"), b -> {
            b.withFlags(ACC_PUBLIC | ACC_ABSTRACT | ACC_SUPER);
            b.with(types.findAttribute(Attributes.signature()).orElseThrow());
            b.with(types.findAttribute(Attributes.runtimeVisibleTypeAnnotations()).orElseThrow());
            b.withField("field", ClassDesc.of("java.util.List"), f -> {
                f.with(field.findAttribute(Attributes.signature()).orElseThrow());
                f.with(field.findAttribute(Attributes.runtimeVisibleTypeAnnotations()).orElseThrow());
                f.with(field.findAttribute(Attributes.runtimeInvisibleTypeAnnotations()).orElseThrow());
            });
            b.withMethod("test", MethodTypeDesc.ofDescriptor("(Ljava/lang/Object;)Ljava/lang/String;"),
                    ACC_PUBLIC | ACC_ABSTRACT, m -> {
                m.with(method.findAttribute(Attributes.signature()).orElseThrow());
                m.with(method.findAttribute(Attributes.exceptions()).orElseThrow());
                m.with(method.findAttribute(Attributes.runtimeVisibleTypeAnnotations()).orElseThrow());
            });
        });
        Files.write(root.resolve("Typed.class"), typed);
        var model = cf.parse(AnnotationBuildProbe.class.getResourceAsStream("sample.bin").readAllBytes());
        var record = model.findAttribute(Attributes.record()).orElseThrow();
        var component = record.components().get(0);
        var visible = component.findAttribute(Attributes.runtimeVisibleAnnotations()).orElseThrow();
        var hidden = component.findAttribute(Attributes.runtimeInvisibleAnnotations()).orElseThrow();
        var marker = Annotation.of(ClassDesc.of("java.lang.Deprecated"),
                AnnotationElement.ofString("since", "25"), AnnotationElement.ofBoolean("forRemoval", true));
        var generated = cf.build(ClassDesc.of("Marked"), b -> {
            b.withFlags(ACC_PUBLIC | ACC_FINAL | ACC_SUPER);
            b.withSuperclass(ClassDesc.of("java.lang.Record"));
            b.with(RuntimeVisibleAnnotationsAttribute.of(marker));
            b.with(hidden);
            b.with(record);
            b.withField("x", ClassDesc.ofDescriptor("I"), f -> {
                f.withFlags(ACC_PRIVATE | ACC_FINAL);
                f.with(visible);
                f.with(hidden);
            });
            b.withMethod("run", MethodTypeDesc.ofDescriptor("(JI)V"), ACC_PUBLIC | ACC_STATIC, m -> {
                m.with(visible);
                m.with(hidden);
                m.with(RuntimeVisibleParameterAnnotationsAttribute.of(List.of(List.of(), visible.annotations())));
                m.with(RuntimeInvisibleParameterAnnotationsAttribute.of(List.of(hidden.annotations(), List.of())));
                m.withCode(c -> c.return_());
            });
        });
        Files.write(root.resolve("Marked.class"), generated);
        var defaults = cf.build(ClassDesc.of("Defaults"), b -> {
            b.withFlags(ACC_PUBLIC | ACC_ABSTRACT | ACC_INTERFACE | ACC_ANNOTATION);
            b.withInterfaceSymbols(ClassDesc.of("java.lang.annotation.Annotation"));
            b.withMethod("numbers", MethodTypeDesc.ofDescriptor("()[I"), ACC_PUBLIC | ACC_ABSTRACT, m ->
                m.with(AnnotationDefaultAttribute.of(AnnotationValue.ofArray(
                        AnnotationValue.ofInt(9), AnnotationValue.ofInt(-17)))));
        });
        Files.write(root.resolve("Defaults.class"), defaults);
    }
}
