public class InitializationReentryProbe {
    static class Parent {
        static int first = 7;
        static int value = fail();
        static int fail() {
            System.out.println("child during parent " + Child.copy);
            throw new CallbackError("parent");
        }
    }
    static class Child extends Parent {
        static int copy = Parent.first + Parent.value;
    }
    static class CallbackError extends Error {
        CallbackError(String message) { super(message); }
        public StackTraceElement[] getStackTrace() {
            System.out.println("callback " + Parent.first);
            return super.getStackTrace();
        }
    }
    static class Empty {
        static int value = fail();
        static int fail() { throw new Error(""); }
    }
    static class NullFailure {
        static int value = fail(null);
        static int fail(String msg) { return msg.length(); }
    }
    static class Disabled {
        static int value = fail();
        static int fail() { throw new SilentError(); }
    }
    static class SilentError extends Error {
        SilentError() { super("silent", null, false, false); }
    }
    static class LongDetail {
        static int value = fail();
        static int fail() {
            StringBuilder detail = new StringBuilder();
            for (int i = 0; i < 666; i++) detail.append('東');
            throw new IllegalArgumentException(detail.append('北').toString());
        }
    }
    static class LongThread {
        static int value = fail();
        static int fail() {
            StringBuilder name = new StringBuilder();
            for (int i = 0; i < 800; i++) name.append("東");
            Thread.currentThread().setName(name.toString());
            throw new IllegalStateException();
        }
    }
    static int read(int n) {
        switch (n) {
            case 0: return Parent.value;
            case 1: return Child.copy;
            case 2: return Empty.value;
            case 3: return NullFailure.value;
            case 4: return Disabled.value;
            case 5: return LongDetail.value;
            default: return LongThread.value;
        }
    }
    public static void main(String[] args) {
        for (int n = 0; n < 7; n++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                Thread.currentThread().setName("init-" + attempt + "-東京");
                try {
                    System.out.println(read(n));
                } catch (Throwable ex) {
                    System.out.println(ex);
                    if (attempt == 1 && ex.getCause() != null) {
                        String text = ex.getCause().toString();
                        if (text.length() > 200) {
                            System.out.println(text.length() + " " + text.hashCode()
                                    + " " + (int) text.charAt(text.length() - 1));
                        } else {
                            System.out.println(text);
                        }
                        System.out.println(ex.getCause().getStackTrace().length);
                    }
                }
            }
        }
    }
}
