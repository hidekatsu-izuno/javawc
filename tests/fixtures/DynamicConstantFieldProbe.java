import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;

public class DynamicConstantFieldProbe {
    static int arguments;
    static int initializedAfter = -1;

    static int argument() { return ++arguments + 8; }

    static class Base {
        static { initializedAfter = arguments; }

        public static long number = 3;
        public static final int READ_ONLY = 4;
        public static Object boxed = Integer.valueOf(17);
        public static String text = "initial";
        public long value = 5;
        private int privateValue = 6;
    }

    static class Derived extends Base {
        static { System.out.println("derived initialization"); }
    }

    static class Uninitialized {
        static { System.out.println("unexpected initialization"); }
        public static int number = 22;
    }

    public static void main(String[] args) {
        System.out.println("before " + initializedAfter);
        System.out.println("static setter " + FieldValues.setStatic() + " " + initializedAfter);
        System.out.println("static getter " + FieldValues.getStatic());
        Base.number = 13;
        System.out.println("static cache " + FieldValues.setStatic() + " " + FieldValues.getStatic()
                + " " + FieldValues.getAnotherStatic());
        System.out.println("reference " + FieldValues.replaceText() + " " + FieldValues.getText());
        System.out.println("unboxing " + FieldValues.getBoxed());
        System.out.println("final and mirror " + FieldValues.readOnly() + " " + (FieldValues.mirror() == int.class));

        Base receiver = FieldValues.receiver();
        System.out.println("instance getter " + FieldValues.getInstance());
        System.out.println("instance setter " + FieldValues.setInstance() + " " + receiver.value);
        receiver.value = 21;
        System.out.println("instance cache " + FieldValues.setInstance() + " " + FieldValues.getInstance()
                + " " + FieldValues.getAnotherInstance());
        for (int i = 0; i < 8; i++) {
            try {
                switch (i) {
                    case 0: FieldValues.nullReceiver(); break;
                    case 1: FieldValues.wrongValue(); break;
                    case 2: FieldValues.writeFinal(); break;
                    case 3: FieldValues.getPrivate(); break;
                    case 4: FieldValues.staticMismatch(); break;
                    case 5: FieldValues.missing(); break;
                    case 6: FieldValues.badArity(); break;
                    default: FieldValues.badReturn();
                }
            } catch (LinkageError expected) {
                Throwable cause = expected.getCause();
                System.out.println("failure " + i + " " + expected.getClass().getSimpleName() + " "
                        + (cause == null ? "-" : cause.getClass().getSimpleName()));
            }
        }
        try {
            FieldValues.writeFinal();
        } catch (IllegalAccessError expected) {
            Throwable cause = expected.getCause();
            System.out.println("replay " + (cause == null ? "-" : cause.getClass().getSimpleName()));
        }
    }
}

// The generator replaces this class after javac type-checks the probe.
class FieldValues {
    static double setStatic() { throw new AssertionError(); }
    static long getStatic() { throw new AssertionError(); }
    static long getAnotherStatic() { throw new AssertionError(); }
    static Object replaceText() { throw new AssertionError(); }
    static String getText() { throw new AssertionError(); }
    static long getBoxed() { throw new AssertionError(); }
    static int readOnly() { throw new AssertionError(); }
    static Class<?> mirror() { throw new AssertionError(); }
    static DynamicConstantFieldProbe.Base receiver() { throw new AssertionError(); }
    static long getInstance() { throw new AssertionError(); }
    static Object setInstance() { throw new AssertionError(); }
    static long getAnotherInstance() { throw new AssertionError(); }
    static long nullReceiver() { throw new AssertionError(); }
    static Object wrongValue() { throw new AssertionError(); }
    static Object writeFinal() { throw new AssertionError(); }
    static int getPrivate() { throw new AssertionError(); }
    static long staticMismatch() { throw new AssertionError(); }
    static int missing() { throw new AssertionError(); }
    static long badArity() { throw new AssertionError(); }
    static byte badReturn() { throw new AssertionError(); }
}

class WriteFieldValues {
    private static final ClassDesc PROBE = ClassDesc.of("DynamicConstantFieldProbe");
    private static final ClassDesc BASE = ClassDesc.of("DynamicConstantFieldProbe$Base");
    private static final ClassDesc DERIVED = ClassDesc.of("DynamicConstantFieldProbe$Derived");
    private static final ClassDesc UNINITIALIZED = ClassDesc.of("DynamicConstantFieldProbe$Uninitialized");

    private static DynamicConstantDesc<?> invoke(String name, ClassDesc type, ConstantDesc... args) {
        return DynamicConstantDesc.ofNamed(BSM_INVOKE, name, type, args);
    }

    private static void load(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            switch (type.descriptorString()) {
                case "J" -> code.lreturn();
                case "D" -> code.dreturn();
                case "B", "I" -> code.ireturn();
                default -> code.areturn();
            }
        });
    }

    public static void main(String[] args) throws Exception {
        var getStatic = MethodHandleDesc.ofField(Kind.STATIC_GETTER, DERIVED, "number", CD_long);
        var setStatic = MethodHandleDesc.ofField(Kind.STATIC_SETTER, DERIVED, "number", CD_long);
        var getText = MethodHandleDesc.ofField(Kind.STATIC_GETTER, BASE, "text", CD_String);
        var setText = MethodHandleDesc.ofField(Kind.STATIC_SETTER, BASE, "text", CD_String);
        var getInstance = MethodHandleDesc.ofField(Kind.GETTER, BASE, "value", CD_long);
        var setInstance = MethodHandleDesc.ofField(Kind.SETTER, BASE, "value", CD_long);
        var argument = invoke("argument", CD_int,
                MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "argument", MethodTypeDesc.of(CD_int)));
        var receiver = invoke("receiver", BASE, MethodHandleDesc.ofConstructor(BASE));
        var nullReceiver = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "none", BASE);

        byte[] classfile = ClassFile.of().build(ClassDesc.of("FieldValues"), builder -> {
            builder.withVersion(55, 0);
            load(builder, "getStatic", invoke("getStatic", CD_long, getStatic));
            load(builder, "setStatic", invoke("setStatic", CD_double, setStatic, argument));
            load(builder, "getAnotherStatic", invoke("getAnotherStatic", CD_long, getStatic));
            load(builder, "replaceText", invoke("replaceText", CD_Object, setText, "updated"));
            load(builder, "getText", invoke("getText", CD_String, getText));
            load(builder, "getBoxed", invoke("getBoxed", CD_long,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, BASE, "boxed", CD_Object)));
            load(builder, "readOnly", invoke("readOnly", CD_int,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, BASE, "READ_ONLY", CD_int)));
            load(builder, "mirror", invoke("mirror", CD_Class,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, CD_Integer, "TYPE", CD_Class)));
            load(builder, "receiver", receiver);
            load(builder, "getInstance", invoke("getInstance", CD_long, getInstance, receiver));
            load(builder, "setInstance", invoke("setInstance", CD_Object, setInstance, receiver, 71));
            load(builder, "getAnotherInstance", invoke("getAnotherInstance", CD_long, getInstance, receiver));
            load(builder, "nullReceiver", invoke("nullReceiver", CD_long, getInstance, nullReceiver));
            load(builder, "wrongValue", invoke("wrongValue", CD_Object, setInstance, nullReceiver, "wrong"));
            load(builder, "writeFinal", invoke("writeFinal", CD_Object,
                    MethodHandleDesc.ofField(Kind.STATIC_SETTER, BASE, "READ_ONLY", CD_int), 11));
            load(builder, "getPrivate", invoke("getPrivate", CD_int,
                    MethodHandleDesc.ofField(Kind.GETTER, BASE, "privateValue", CD_int), receiver));
            load(builder, "staticMismatch", invoke("staticMismatch", CD_long,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, BASE, "value", CD_long)));
            load(builder, "missing", invoke("missing", CD_int,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, BASE, "missing", CD_int)));
            load(builder, "badArity", invoke("badArity", CD_long, getStatic, 1));
            load(builder, "badReturn", invoke("badReturn", CD_byte,
                    MethodHandleDesc.ofField(Kind.STATIC_GETTER, UNINITIALIZED, "number", CD_int)));
        });
        Files.write(Path.of(args[0], "FieldValues.class"), classfile);
    }
}
