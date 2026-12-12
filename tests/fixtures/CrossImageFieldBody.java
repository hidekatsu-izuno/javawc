package crossimagefield;

import java.lang.reflect.Field;
import java.lang.reflect.Member;

public final class CrossImageFieldBody extends CrossImageFieldProbe.Target
        implements CrossImageFieldProbe.Access {
    private int body = 27;

    public String check(Field field, Object receiver) {
        try {
            return Boolean.toString(field.canAccess(receiver));
        } catch (IllegalArgumentException failure) {
            return failure.getMessage();
        }
    }

    public String metadata(Field field, Field expected) {
        Member member = field;
        return member.getName() + "/" + field.getType().getTypeName() + "/"
                + field.getGenericType().getTypeName() + "/" + field.isAnnotationPresent(CrossImageFieldProbe.Mark.class)
                + "/" + field.getAnnotation(CrossImageFieldProbe.Mark.class).annotationType().getName()
                + "/" + field.getModifiers() + "/" + field.isSynthetic() + "/" + field.isEnumConstant()
                + "/" + field.hashCode() + "/" + field.equals(expected)
                + "/" + field.toString() + "/" + field.toGenericString();
    }

    public String exchange(Field field, Object receiver, Object value) throws Exception {
        Object old = field.get(receiver);
        field.set(receiver, value);
        return old + "/" + field.get(receiver);
    }

    public String primitives(Field field, Object receiver) throws Exception {
        long old = field.getLong(receiver);
        field.setByte(receiver, (byte) 45);
        return old + "/" + field.getDouble(receiver);
    }

    public String override(Field field, Object receiver) {
        return field.trySetAccessible() + "/" + field.canAccess(receiver);
    }

    public String failure(Field field, Object receiver, Object value) {
        try {
            field.set(receiver, value);
            return "ok";
        } catch (IllegalAccessException failure) {
            return "access";
        } catch (IllegalArgumentException failure) {
            return "argument";
        } catch (NullPointerException failure) {
            return "null";
        }
    }

    public Field inherited(String name) throws Exception {
        return CrossImageFieldProbe.Target.class.getField(name);
    }

    public Field own() throws Exception {
        return getClass().getDeclaredField("body");
    }
}
