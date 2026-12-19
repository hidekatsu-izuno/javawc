import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;

public class ClassFileOptionsProbe {
    public static void main(String[] args) throws Exception {
        // 1. ClassFile.of(Option...) and withOptions
        ClassFile cf = ClassFile.of(
            ClassFile.DebugElementsOption.DROP_DEBUG,
            ClassFile.LineNumbersOption.PASS_LINE_NUMBERS,
            ClassFile.StackMapsOption.GENERATE_STACK_MAPS
        );
        ClassFile cf2 = cf.withOptions(ClassFile.ShortJumpsOption.FIX_SHORT_JUMPS);
        System.out.println("cf-nonnull " + (cf != null) + " " + (cf2 != null));

        // Option interface checks
        ClassFile.Option opt1 = ClassFile.AttributesProcessingOption.PASS_ALL_ATTRIBUTES;
        ClassFile.Option opt2 = ClassFile.ConstantPoolSharingOption.SHARED_POOL;
        ClassFile.Option opt3 = ClassFile.DeadCodeOption.KEEP_DEAD_CODE;
        ClassFile.Option opt4 = ClassFile.DeadLabelsOption.DROP_DEAD_LABELS;
        System.out.println("opt-instances "
            + (opt1 instanceof ClassFile.Option) + " "
            + (opt2 instanceof ClassFile.Option) + " "
            + (opt3 instanceof ClassFile.Option) + " "
            + (opt4 instanceof ClassFile.Option));

        // 2. AttributeMapperOption & ClassHierarchyResolverOption
        java.util.function.Function<Utf8Entry, AttributeMapper<?>> fn = name -> null;
        ClassFile.AttributeMapperOption amo = ClassFile.AttributeMapperOption.of(fn);
        System.out.println("amo " + (amo.attributeMapper() == fn));

        ClassHierarchyResolver mapResolver = ClassHierarchyResolver.of(
            List.of(ClassDesc.of("demo.MyIface")),
            Map.of(ClassDesc.of("demo.Sub"), ClassDesc.of("demo.Base"))
        );
        ClassFile.ClassHierarchyResolverOption chro = ClassFile.ClassHierarchyResolverOption.of(mapResolver);
        System.out.println("chro " + (chro.classHierarchyResolver() == mapResolver));

        // 3. ClassHierarchyResolver behavior
        ClassHierarchyResolver.ClassHierarchyInfo i1 = mapResolver.getClassInfo(ClassDesc.of("demo.MyIface"));
        ClassHierarchyResolver.ClassHierarchyInfo i2 = mapResolver.getClassInfo(ClassDesc.of("demo.Sub"));
        ClassHierarchyResolver.ClassHierarchyInfo i3 = mapResolver.getClassInfo(ClassDesc.of("demo.Unknown"));
        System.out.println("mapResolver " + (i1 != null) + " " + (i2 != null) + " " + (i3 == null));

        ClassHierarchyResolver fallback = mapResolver.orElse(ClassHierarchyResolver.defaultResolver()).cached();
        System.out.println("fallback-str " + (fallback.getClassInfo(ClassDesc.of("java.lang.String")) != null));
        System.out.println("fallback-iface " + (fallback.getClassInfo(ClassDesc.of("java.lang.Runnable")) != null));
        System.out.println("fallback-missing " + (fallback.getClassInfo(ClassDesc.of("no.such.ClassName")) == null));

        // 4. AttributeMapper.stability()
        System.out.println("stability "
            + Attributes.deprecated().stability() + " "
            + Attributes.synthetic().stability() + " "
            + Attributes.constantValue().stability() + " "
            + Attributes.lineNumberTable().stability() + " "
            + Attributes.stackMapTable().stability() + " "
            + Attributes.runtimeVisibleTypeAnnotations().stability());

        // 5. parse(Path), ClassEntry.constantValue/matches, Utf8Entry.isFieldType/isMethodType, ClassModel.constantPool
        byte[] bytes = ClassFileOptionsProbe.class.getResourceAsStream("ClassFileOptionsProbe.class").readAllBytes();
        Path tmp = Files.createTempFile("cfopt", ".class");
        try {
            Files.write(tmp, bytes);
            ClassModel model = cf.parse(tmp);
            ClassEntry self = model.thisClass();
            ClassDesc selfDesc = ClassDesc.of("ClassFileOptionsProbe");
            System.out.println("self " + self.constantValue().equals(selfDesc)
                + " " + self.matches(selfDesc)
                + " " + self.matches(ClassDesc.of("java.lang.Object")));
            MethodModel mainMethod = model.methods().stream()
                .filter(m -> m.methodName().equalsString("main"))
                .findFirst().orElseThrow();
            MethodTypeDesc mainDesc = MethodTypeDesc.ofDescriptor("([Ljava/lang/String;)V");
            System.out.println("utf8-method "
                + mainMethod.methodType().isMethodType(mainDesc) + " "
                + mainMethod.methodType().isMethodType(MethodTypeDesc.ofDescriptor("()V")) + " "
                + mainMethod.methodName().isFieldType(ClassDesc.of("java.lang.String")));
            System.out.println("cp-nonnull " + (model.constantPool() != null));

            // 6. Superclass.of and Interfaces.of / ofSymbols
            Superclass sc = Superclass.of(self);
            System.out.println("sc " + sc.superclassEntry().asInternalName());
            Interfaces if1 = Interfaces.of(self);
            Interfaces if2 = Interfaces.of(List.of(self));
            Interfaces if3 = Interfaces.ofSymbols(ClassDesc.of("java.lang.Runnable"), ClassDesc.of("java.lang.AutoCloseable"));
            Interfaces if4 = Interfaces.ofSymbols(List.of(ClassDesc.of("java.lang.Comparable")));
            System.out.println("ifaces " + if1.interfaces().size() + " " + if2.interfaces().size() + " "
                + if3.interfaces().get(0).asInternalName() + " " + if3.interfaces().get(1).asInternalName() + " "
                + if4.interfaces().get(0).asInternalName());
        } finally {
            Files.deleteIfExists(tmp);
        }

        // 7. Null checks
        try {
            ClassFile.of((ClassFile.Option) null);
            System.out.println("unexpected");
        } catch (NullPointerException e) {
            System.out.println("null-opt NPE");
        }
    }
}
