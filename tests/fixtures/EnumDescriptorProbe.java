import java.lang.Enum.EnumDesc;
import java.lang.constant.ClassDesc;
import java.lang.constant.Constable;
import java.lang.constant.ConstantDesc;
import java.lang.constant.ConstantDescs;
import java.lang.invoke.MethodHandles;

public class EnumDescriptorProbe {
    public enum State {
        FIRST { public String toString() { return "custom"; } }, SECOND
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        ClassDesc type = ClassDesc.of(State.class.getName());
        for (State state : State.values()) {
            EnumDesc<State> d = state.describeConstable().get();
            EnumDesc<State> factory = EnumDesc.of(type, state.name());
            System.out.println(d);
            System.out.println(d.constantName());
            System.out.println(d.constantType().descriptorString());
            System.out.println(d.bootstrapMethod() == ConstantDescs.BSM_ENUM_CONSTANT);
            System.out.println(d.bootstrapArgs().length);
            System.out.println(d.bootstrapArgsList().size());
            System.out.println(factory.equals(d) && d.hashCode() == factory.hashCode());
            System.out.println(d.equals(((Constable) state).describeConstable().get()));
            System.out.println(d.resolveConstantDesc(lookup) == state);
            System.out.println(((ConstantDesc) factory).resolveConstantDesc(lookup) == state);
        }
        System.out.println(State.FIRST.describeConstable().equals(State.SECOND.describeConstable()));
        for (String name : new String[]{null, "", "bad.name", "bad/name", "<bad>", "MISSING"}) {
            try {
                EnumDesc.of(type, name).resolveConstantDesc(lookup);
                throw new AssertionError();
            } catch (NullPointerException | IllegalArgumentException expected) {
                System.out.println(expected.getClass().getName());
            }
        }
    }
}
