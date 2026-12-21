import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.Optional;
import static java.lang.classfile.ClassFile.*;

public class MetadataBuildProbe {
    static void methods(ClassBuilder b, MethodParametersAttribute parameters) {
        b.withMethod("sample", MethodTypeDesc.ofDescriptor("(IJ)V"), ACC_PUBLIC | ACC_STATIC, m -> {
            m.with(parameters);
            m.withCode(c -> c.return_());
        });
        b.withMethodBody("main", MethodTypeDesc.ofDescriptor("([Ljava/lang/String;)V"),
                ACC_PUBLIC | ACC_STATIC, c -> c.return_());
    }

    static byte[] record(ClassFile cf, RecordAttribute attr) {
        return cf.build(ClassDesc.of("Tuple"), b -> {
            b.withFlags(ACC_PUBLIC | ACC_FINAL | ACC_SUPER);
            b.withSuperclass(ClassDesc.of("java.lang.Record"));
            b.with(SourceFileAttribute.of("Tuple.java"));
            b.with(attr);
            b.with(CompilationIDAttribute.of("after-record"));
            b.withMethodBody("main", MethodTypeDesc.ofDescriptor("([Ljava/lang/String;)V"),
                    ACC_PUBLIC | ACC_STATIC, c -> c.return_());
        });
    }

    public static void main(String[] args) throws Exception {
        var cf = ClassFile.of();
        var out = Path.of(args[0]);
        var list = RecordComponentInfo.of("items", ClassDesc.of("java.util.List"),
                SignatureAttribute.of(Signature.parseFrom("Ljava/util/List<Ljava/lang/String;>;")));
        var count = RecordComponentInfo.of("count", ClassDesc.ofDescriptor("I"));
        var tuple = record(cf, RecordAttribute.of(list, count));
        Files.write(out.resolve("Tuple.class"), tuple);
        var parsed = cf.parse(tuple).findAttribute(Attributes.record()).orElseThrow();
        Files.write(out.resolve("tuple-copy.bin"), record(cf, parsed));
        Files.write(out.resolve("empty.bin"), record(cf, RecordAttribute.of()));
        var owner = ClassDesc.of("MetadataBuildProbe");
        var type = ClassDesc.of("Generated");
        var nested = ClassDesc.of("MetadataBuildProbe$Nested");
        for (boolean named : new boolean[]{true, false}) {
            var bytes = cf.build(type, b -> {
                b.with(SourceIDAttribute.of("入力.java"));
                b.with(CompilationIDAttribute.of("build-25"));
                b.with(EnclosingMethodAttribute.of(owner,
                        named ? Optional.of("main") : Optional.empty(),
                        named ? Optional.of(MethodTypeDesc.ofDescriptor("([Ljava/lang/String;)V")) : Optional.empty()));
                b.with(InnerClassesAttribute.of(
                        InnerClassInfo.of(nested, Optional.of(owner), Optional.of("Nested"), ACC_STATIC | ACC_FINAL),
                        InnerClassInfo.of(type, Optional.empty(), named ? Optional.of("Local") : Optional.empty(), 0)));
                methods(b, MethodParametersAttribute.of(
                        MethodParameterInfo.ofParameter(Optional.of("数"), ACC_FINAL),
                        MethodParameterInfo.ofParameter(Optional.empty(), ACC_SYNTHETIC | ACC_MANDATED)));
            });
            var model = cf.parse(bytes);
            var params = model.methods().get(0).findAttribute(Attributes.methodParameters()).orElseThrow();
            var enclosing = model.findAttribute(Attributes.enclosingMethod()).orElseThrow();
            var inner = model.findAttribute(Attributes.innerClasses()).orElseThrow();
            System.out.println(enclosing.enclosingMethod().isPresent() + " " + inner.classes().size());
            for (var param : params.parameters()) {
                System.out.println(param.name().isPresent() + " " + param.flagsMask());
            }
            var rebuilt = cf.build(type, b -> {
                b.with(model.findAttribute(Attributes.sourceId()).orElseThrow());
                b.with(model.findAttribute(Attributes.compilationId()).orElseThrow());
                b.with(enclosing);
                b.with(inner);
                methods(b, params);
            });
            Files.write(out.resolve(named ? "Generated.class" : "anonymous.bin"), bytes);
            Files.write(out.resolve(named ? "copy.bin" : "init.bin"), rebuilt);
        }
    }
}
