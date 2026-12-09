import java.lang.reflect.Method;

public class ReflectionLookupProbe {
    public interface Contract {
        int MARKER = 13;

        default int defaultValue() {
            return 17;
        }
    }

    public static class Base implements Contract {
        public Number value() {
            return 1;
        }
    }

    public static class Subject extends Base {
        final int initial;

        public Subject(int initial) {
            this.initial = initial;
        }

        @Override
        public Integer value() {
            return initial;
        }

        public int value(int offset) {
            return initial + offset;
        }

        private static int lateLookup(String name) throws Exception {
            return (Integer) Subject.class.getDeclaredMethod(name).invoke(null);
        }

        public static int lateValue() {
            return 29;
        }
    }

    public static void main(String[] arguments) throws Exception {
        Subject subject = Subject.class.getConstructor(int.class).newInstance(7);
        Method value = Subject.class.getMethod("value");
        System.out.println(value.getReturnType().getName());
        System.out.println(value.invoke(subject));
        System.out.println(Subject.class.getMethod("value", int.class).invoke(subject, 5));
        System.out.println(Subject.class.getMethod("defaultValue").getDeclaringClass().getName());
        System.out.println(Subject.class.getMethod("defaultValue").invoke(subject));
        System.out.println(Subject.class.getField("MARKER").getInt(null));
        System.out.println(subject.getClass().getMethod("value").invoke(subject));

        Method late = Subject.class.getDeclaredMethod("lateLookup", String.class);
        late.setAccessible(true);
        System.out.println(late.invoke(null, arguments[0]));

        Class<?> target = arguments.length == 1 ? Subject.class : Base.class;
        System.out.println(target.getMethod("value").getDeclaringClass().getName());
        try {
            System.out.println(Subject.class.getDeclaredMethod("defaultValue"));
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        try {
            System.out.println(target.getMethod("notAMethod"));
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        try {
            Class<?> receiver = null;
            receiver.getDeclaredField("initial");
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }

        int found = 0;
        for (Method method : Base.class.getDeclaredMethods()) {
            if (method.getName().equals("value")) found++;
        }
        System.out.println(found);
    }
}
