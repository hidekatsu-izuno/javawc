import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.reflect.AccessFlag;
import java.util.List;
import java.util.Optional;

public class ClassNestingProbe {
    static final Object anonymous = new Object() {};
    static Object create(int[] a, long b) {
        class Local {}
        return new Local();
    }

    static void show(EnclosingMethodAttribute attr) {
        System.out.println(attr.enclosingClass().asInternalName());
        if (attr.enclosingMethod().isPresent()) {
            var pair = attr.enclosingMethod().get();
            if (pair.name() != attr.enclosingMethodName().get()
                    || pair.type() != attr.enclosingMethodType().get()) throw new AssertionError();
            System.out.println(pair.name().stringValue());
            System.out.println(pair.type().stringValue());
            System.out.println(attr.enclosingMethodTypeSymbol().get().descriptorString());
        } else {
            System.out.println(attr.enclosingMethodName().isEmpty()
                    && attr.enclosingMethodType().isEmpty() && attr.enclosingMethodTypeSymbol().isEmpty());
        }
    }

    static void inspect(String resource) throws Exception {
        byte[] bytes = ClassNestingProbe.class.getResourceAsStream(resource).readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var attr = model.findAttribute(Attributes.enclosingMethod()).orElseThrow();
        show(attr);
        if (attr.enclosingMethod().isPresent()) {
            var pair = attr.enclosingMethod().get();
            var pool = model.constantPool();
            if (pair.constantPool() != pool || pool.entryByIndex(pair.index()) != pair
                    || pool.entryByIndex(pair.name().index()) != pair.name()
                    || pool.entryByIndex(pair.type().index()) != pair.type())
                throw new AssertionError();
            System.out.println("method index " + pair.index());
        }
        show(EnclosingMethodAttribute.of(attr.enclosingClass(), attr.enclosingMethod()));
        for (var row : model.findAttribute(Attributes.innerClasses()).orElseThrow().classes()) {
            var copy = InnerClassInfo.of(row.innerClass(), row.outerClass(), row.innerName(), row.flagsMask());
            System.out.println(copy.innerClass().asInternalName() + " " + copy.flagsMask());
            if (copy.innerName().isPresent()) System.out.println(copy.innerName().get().stringValue());
        }
    }

    public static void main(String[] args) throws Exception {
        inspect("local.bin");
        inspect("anonymous.bin");
        var owner = ClassDesc.of("p.Top");
        var inner = ClassDesc.of("p.Top$Nested");
        var type = MethodTypeDesc.ofDescriptor("(I)V");
        show(EnclosingMethodAttribute.of(owner, Optional.of("run"), Optional.of(type)));
        show(EnclosingMethodAttribute.of(owner, Optional.empty(), Optional.of(type)));
        show(EnclosingMethodAttribute.of(owner, Optional.of("run"), Optional.empty()));
        var row = InnerClassInfo.of(inner, Optional.of(owner), Optional.of("Nested"),
                AccessFlag.PUBLIC, AccessFlag.STATIC);
        var second = InnerClassInfo.of(inner, Optional.empty(), Optional.empty(), 0x8000);
        var rows = new InnerClassInfo[] {row, second};
        var attr = InnerClassesAttribute.of(rows);
        rows[0] = second;
        for (var entry : InnerClassesAttribute.of(attr.classes()).classes()) {
            System.out.println(entry.innerClass().asInternalName() + " " + entry.flagsMask());
            if (entry.outerClass().isPresent()) {
                System.out.println(entry.outerClass().get().asInternalName());
                System.out.println(entry.innerName().get().stringValue());
                System.out.println(entry.has(AccessFlag.STATIC));
            }
        }
        try {
            InnerClassInfo.of(inner, Optional.empty(), Optional.empty(), AccessFlag.NATIVE);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid flag");
        }
    }
}
