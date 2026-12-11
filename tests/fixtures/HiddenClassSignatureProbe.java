package hiddencheck;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class HiddenClassSignatureProbe {
    public static final class Body {
        public Body field;
        public Body[] array;

        public Body() {}

        public Body(Body value) {
            field = value;
        }

        public Body pass(Body value) {
            return value;
        }

        public Body[] passArray(Body[] value) {
            return value;
        }

        public static Class<?> selfLiteral() {
            return Body.class;
        }

        public static Class<?> arrayLiteral() {
            return Body[].class;
        }

        public static Object newArray() {
            return new Body[1];
        }

        public static Object newMatrix() {
            return new Body[1][1];
        }
    }

    public static final class MissingNominal {
        public MissingNominal field;

        public MissingNominal pass(MissingNominal value) {
            return value;
        }
    }

    public static final class InvalidReturn {
        public static InvalidReturn make() {
            return new InvalidReturn();
        }
    }

    public static final class HiddenException extends RuntimeException {
        public static Object catchOwnType() {
            try {
                throw new HiddenException();
            } catch (HiddenException expected) {
                return expected;
            }
        }
    }

    private static byte[] bytes(String name) throws Exception {
        try (InputStream input = HiddenClassSignatureProbe.class.getResourceAsStream("/" + name + ".bin")) {
            return input.readAllBytes();
        }
    }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        byte[] body = bytes("body");
        Class<?> first = lookup.defineHiddenClass(body, false).lookupClass();
        Class<?> second = lookup.defineHiddenClass(body, false).lookupClass();
        Body nominal = new Body();
        Object receiver = first.getDeclaredConstructor(Body.class).newInstance(nominal);
        Field field = first.getDeclaredField("field");
        Field array = first.getField("array");
        Method pass = first.getDeclaredMethod("pass", Body.class);
        Method passArray = first.getMethod("passArray", Body[].class);
        System.out.println("method:" + (pass.getReturnType() == Body.class)
                + ":" + (pass.getParameterTypes()[0] == Body.class)
                + ":" + (pass.invoke(receiver, nominal) == nominal));
        Body[] values = {nominal};
        array.set(receiver, values);
        System.out.println("field:" + (field.getType() == Body.class)
                + ":" + (field.get(receiver) == nominal)
                + ":" + (array.getType() == Body[].class)
                + ":" + (array.get(receiver) == values));
        System.out.println("array signature:" + (passArray.getParameterTypes()[0] == Body[].class)
                + ":" + (passArray.getReturnType() == Body[].class)
                + ":" + (passArray.invoke(receiver, (Object) values) == values));
        try {
            first.getDeclaredMethod("pass", first);
            throw new AssertionError("Hidden mirror matched its nominal descriptor");
        } catch (NoSuchMethodException expected) {
            System.out.println("hidden parameter rejected");
        }
        try {
            first.getConstructor(second);
            throw new AssertionError("Unrelated hidden mirror matched the constructor descriptor");
        } catch (NoSuchMethodException expected) {
            System.out.println("other hidden parameter rejected");
        }
        try {
            field.set(receiver, receiver);
            throw new AssertionError("Hidden object assigned to nominal field");
        } catch (IllegalArgumentException expected) {
            System.out.println("hidden field value rejected");
        }
        Class<?> hiddenArray = first.getMethod("newArray").invoke(null).getClass();
        System.out.println("class constants:" + (first.getMethod("selfLiteral").invoke(null) == first)
                + ":" + (second.getMethod("selfLiteral").invoke(null) == second)
                + ":" + (first.getMethod("arrayLiteral").invoke(null) == Body[].class)
                + ":" + (hiddenArray.getComponentType() == first)
                + ":" + (first.getMethod("newMatrix").invoke(null).getClass() == Body[][].class));
        String binaryName = Body.class.getName();
        String hiddenDescriptor = "L" + binaryName.replace('.', '/') + "."
                + first.getName().substring(binaryName.length() + 1) + ";";
        System.out.println("descriptors:" + (first.descriptorString().equals(hiddenDescriptor))
                + ":" + (hiddenArray.descriptorString().equals("[" + hiddenDescriptor))
                + ":" + Body[].class.descriptorString()
                + ":" + int.class.descriptorString() + ":" + int[][].class.descriptorString()
                + ":" + MethodType.methodType(first, hiddenArray).descriptorString()
                        .equals("([" + hiddenDescriptor + ")" + hiddenDescriptor));

        Class<?> missing = lookup.defineHiddenClass(bytes("missing"), false).lookupClass();
        try {
            missing.getDeclaredMethods();
            throw new AssertionError("Resolved a signature whose nominal class is absent");
        } catch (NoClassDefFoundError expected) {
            System.out.println("missing method type:" + (expected.getCause() instanceof ClassNotFoundException));
        }
        try {
            missing.getDeclaredFields();
            throw new AssertionError("Resolved a field whose nominal class is absent");
        } catch (NoClassDefFoundError expected) {
            System.out.println("missing field type:" + (expected.getCause() instanceof ClassNotFoundException));
        }
        try {
            lookup.defineHiddenClass(bytes("invalid"), false);
            throw new AssertionError("Hidden object accepted as nominal return type");
        } catch (VerifyError expected) {
            System.out.println("invalid nominal return rejected");
        }
        Class<?> throwable = lookup.defineHiddenClass(bytes("throwable"), false).lookupClass();
        System.out.println("hidden catch:" + (throwable.getMethod("catchOwnType").invoke(null).getClass() == throwable));
    }
}
