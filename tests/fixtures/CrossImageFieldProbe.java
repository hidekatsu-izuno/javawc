package crossimagefield;

import java.io.InputStream;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Field;
import java.lang.reflect.Member;
import java.util.List;

public final class CrossImageFieldProbe {
    public interface Access {
        String check(Field field, Object receiver);
        String metadata(Field field, Field expected);
        String exchange(Field field, Object receiver, Object value) throws Exception;
        String primitives(Field field, Object receiver) throws Exception;
        String override(Field field, Object receiver);
        String failure(Field field, Object receiver, Object value);
        Field inherited(String name) throws Exception;
        Field own() throws Exception;
    }

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Mark {}

    public static class Target {
        public long number = 19;
        public static int staticNumber = 41;
        public static final Object CONSTANT = new Object();
        public final int immutable;
        @Mark public List<String> reference;
        protected long inherited = 2;
        protected static int shared = 3;
        int packageNumber = 4;
        private int secret = 5;

        public Target() {
            immutable = 6;
        }
    }

    public static class Cold {
        static {
            System.out.println("initialize Cold");
        }

        public static int value = 69;
    }

    public static class ColdFinal {
        static {
            System.out.println("initialize ColdFinal");
        }

        public static final long value = 71;
    }

    public static class Broken {
        public static int value = fail();

        private static int fail() {
            throw new IllegalStateException("initializer failure");
        }
    }

    private static final class Loader extends ClassLoader {
        Access loadBody() throws Exception {
            try (InputStream stream = CrossImageFieldProbe.class.getResourceAsStream("/field-body.bin")) {
                byte[] bytes = stream.readAllBytes();
                return (Access) defineClass(null, bytes, 0, bytes.length).getConstructor().newInstance();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Access remote = new Loader().loadBody();
        Target target = new Target();
        Field number = Target.class.getField("number");
        Field reference = Target.class.getDeclaredField("reference");
        Field staticNumber = Target.class.getField("staticNumber");
        Field constant = Target.class.getField("CONSTANT");
        Field inherited = Target.class.getDeclaredField("inherited");
        Field shared = Target.class.getDeclaredField("shared");
        Field packageNumber = Target.class.getDeclaredField("packageNumber");
        Field secret = Target.class.getDeclaredField("secret");
        Field immutable = Target.class.getDeclaredField("immutable");
        System.out.println("check " + remote.check(number, target) + "/" + remote.check(number, null)
                + "/" + remote.check(number, new Object()) + "/" + remote.check(staticNumber, target)
                + "/" + remote.check(staticNumber, null));
        System.out.println("protected " + remote.check(inherited, remote) + "/" + remote.check(inherited, target)
                + "/" + remote.check(shared, null) + "/" + remote.check(packageNumber, target));
        System.out.println("primitives " + remote.primitives(number, target) + "/" + target.number
                + "/" + remote.primitives(inherited, remote) + "/" + ((Target) remote).inherited);
        System.out.println("static " + remote.exchange(staticNumber, new Object(), (byte) 42)
                + "/" + Target.staticNumber);
        Field cold = Cold.class.getField("value");
        System.out.println("cold access " + remote.check(cold, null));
        System.out.println("cold value " + remote.exchange(cold, null, (short) 70) + "/" + Cold.value);
        Field coldFinal = ColdFinal.class.getField("value");
        System.out.println("cold final " + remote.failure(coldFinal, null, 72));
        Field broken = Broken.class.getField("value");
        try {
            remote.exchange(broken, null, 1);
            throw new AssertionError("Expected class initialization to fail");
        } catch (ExceptionInInitializerError failure) {
            System.out.println("initializer " + failure.getCause().getMessage());
        }
        try {
            remote.exchange(broken, null, 2);
            throw new AssertionError("Expected the declaring class to remain erroneous");
        } catch (NoClassDefFoundError failure) {
            System.out.println("initializer retry " + failure.getClass().getSimpleName());
        }
        System.out.println("override " + remote.check(secret, target) + "/" + remote.override(secret, target)
                + "/" + secret.canAccess(target) + "/" + remote.exchange(secret, target, (short) 17));
        secret.setAccessible(false);
        System.out.println("reset " + remote.check(secret, target) + "/"
                + remote.failure(secret, target, 1) + "/" + target.secret);
        System.out.println("invalid " + remote.failure(number, null, 1) + "/"
                + remote.failure(number, new Object(), 1) + "/" + remote.failure(number, target, 1.0)
                + "/" + remote.failure(constant, target, new Object()));
        System.out.println("final " + remote.failure(immutable, target, 11) + "/"
                + remote.override(immutable, target) + "/" + remote.exchange(immutable, target, 11));

        List<String> value = List.of("archive");
        System.out.println("reference " + remote.exchange(reference, target, value)
                + "/" + (target.reference == value));
        Field returned = remote.inherited("reference");
        Member member = returned;
        System.out.println("returned " + (returned.getDeclaringClass() == Target.class)
                + "/" + (returned.getType() == List.class) + "/" + member.getName()
                + "/" + (returned.get(target) == value) + "/" + reference.equals(returned)
                + "/" + returned.equals(reference) + "/" + !returned.equals(number));
        System.out.println("metadata " + remote.metadata(reference, returned));
        Field own = remote.own();
        System.out.println("defined " + own.canAccess(remote) + "/" + remote.check(own, remote)
                + "/" + own.trySetAccessible() + "/" + own.getInt(remote));
    }
}
