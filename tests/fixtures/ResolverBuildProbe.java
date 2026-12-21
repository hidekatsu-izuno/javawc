import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassHierarchyResolver;
import java.lang.classfile.ClassTransform;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.CD_Object;

public class ResolverBuildProbe {
    static byte[] generate(ClassFile cf) {
        return cf.build(ClassDesc.of("ResolvedFrames"), b -> {
            b.withMethodBody("<init>", MethodTypeDesc.ofDescriptor("()V"), ACC_PUBLIC,
                    c -> c.aload(0).invokespecial(CD_Object, "<init>", MethodTypeDesc.ofDescriptor("()V")).return_());
            b.withMethodBody("receiver", MethodTypeDesc.ofDescriptor("(LResolvedFrames;I)LResolvedFrames;"),
                    ACC_PUBLIC, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethodBody("asInterface", MethodTypeDesc.ofDescriptor("(LMarker;LFirst;I)LMarker;"),
                    ACC_PUBLIC | ACC_STATIC, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethodBody("choose", MethodTypeDesc.ofDescriptor("(LFirst;LSecond;I)LParent;"),
                    ACC_PUBLIC | ACC_STATIC, c -> {
                var done = c.newLabel();
                c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                 .labelBinding(done).aload(3).areturn();
            });
            b.withMethod("chooseArray", MethodTypeDesc.ofDescriptor("([LSecond;[LFirst;I)[LParent;"),
                    ACC_PUBLIC | ACC_STATIC, m -> m.withCode(c -> {
                var other = c.newLabel();
                var done = c.newLabel();
                c.iload(2).ifeq(other).aload(0).goto_(done)
                 .labelBinding(other).aload(1).labelBinding(done).areturn();
            }));
        });
    }

    public static void main(String[] args) throws Exception {
        var parent = ClassDesc.of("Parent");
        var middle = ClassDesc.of("Middle");
        var resolver = ClassHierarchyResolver.of(List.of(ClassDesc.of("Marker")), Map.of(
                ClassDesc.of("First"), middle, middle, parent,
                ClassDesc.of("Second"), parent, parent, CD_Object));
        var option = ClassHierarchyResolverOption.of(resolver.orElse(ClassHierarchyResolver.defaultResolver()).cached());
        var cf = ClassFile.of(option);
        var path = Path.of(args[0]);
        Files.write(path.resolve("ResolvedFrames.class"), generate(cf));
        Files.write(path.resolve("inherited.class"), generate(cf.withOptions(LineNumbersOption.DROP_LINE_NUMBERS)));
        Files.write(path.resolve("override.class"), generate(ClassFile.of(
                ClassHierarchyResolverOption.of(ClassHierarchyResolver.defaultResolver())).withOptions(option)));
        ClassHierarchyResolver delegated = desc -> resolver.getClassInfo(desc);
        Files.write(path.resolve("callback.class"), generate(ClassFile.of(ClassHierarchyResolverOption.of(delegated))));
        var seed = cf.parse(cf.build(ClassDesc.of("ThroughChain"), b -> {}));
        var append = ClassTransform.endHandler(b -> b.withMethodBody("choose",
                MethodTypeDesc.ofDescriptor("(LFirst;LSecond;I)LParent;"), ACC_PUBLIC | ACC_STATIC, c -> {
                    var done = c.newLabel();
                    c.aload(0).astore(3).iload(2).ifeq(done).aload(1).astore(3)
                     .labelBinding(done).aload(3).areturn();
                }));
        Files.write(path.resolve("ThroughChain.class"), cf.transformClass(seed,
                append.andThen(ClassTransform.ACCEPT_ALL).andThen(ClassTransform.ACCEPT_ALL)));
        if (resolver.getClassInfo(CD_Object) == null) throw new AssertionError("Missing Object");
        try {
            generate(cf.withOptions(ClassHierarchyResolverOption.of(ClassHierarchyResolver.defaultResolver())));
            throw new AssertionError("Missing hierarchy accepted");
        } catch (IllegalArgumentException expected) {
            // The generated code's dependencies are only available to the runner.
        }
    }
}
