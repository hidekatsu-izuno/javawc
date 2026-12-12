public class LateInvocationTarget extends LateInvocationParent implements LateInvocationInterface {
    final int value;

    static {
        System.out.println("target-initialize");
    }

    public LateInvocationTarget(int value) {
        this.value = value;
    }

    public int read(int argument) {
        return value + argument;
    }

    public Object echo(Object value, double precise, float fraction) {
        return precise == -9.125 && fraction == 0.75f ? value : null;
    }

    public void fail(RuntimeException failure) {
        throw failure;
    }

    public void failNew() {
        throw new IllegalStateException("from target");
    }
}

class LateInvocationParent {
    static {
        System.out.println("parent-initialize");
    }

    public static long inherited(int value, long wide) {
        return value + wide;
    }
}

interface LateInvocationInterface {
    default int choose(int value) {
        return 100 + value;
    }
}

interface LateInvocationMore extends LateInvocationInterface {
    @Override default int choose(int value) {
        return 200 + value;
    }
}

class LateInvocationChild extends LateInvocationTarget implements LateInvocationMore {
    LateInvocationChild(int value) {
        super(value);
    }

    @Override public int read(int argument) {
        return 10 + super.read(argument);
    }

    int callSuper(int argument) {
        return super.read(argument) + LateInvocationMore.super.choose(argument);
    }
}
