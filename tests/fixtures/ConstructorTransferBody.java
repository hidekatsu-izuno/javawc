package constructortransfer;

import java.lang.reflect.Constructor;

public final class ConstructorTransferBody implements ConstructorTransferProbe.Access {
    public Object create(Constructor<?> constructor, Object... args) throws Exception {
        return constructor.newInstance(args);
    }

    public boolean enable(Constructor<?> constructor) {
        return constructor.trySetAccessible();
    }

    public Constructor<?> builder() throws Exception {
        return StringBuilder.class.getConstructor(int.class);
    }
}
