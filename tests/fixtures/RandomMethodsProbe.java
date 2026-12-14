import java.lang.invoke.MethodType;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.random.RandomGenerator;
import java.util.random.RandomGeneratorFactory;

public class RandomMethodsProbe {
    public static void main(String[] args) {
        Class<?>[] types = {
            RandomGenerator.class, RandomGeneratorFactory.class,
            RandomGenerator.StreamableGenerator.class, RandomGenerator.SplittableGenerator.class,
            RandomGenerator.JumpableGenerator.class, RandomGenerator.LeapableGenerator.class,
            RandomGenerator.ArbitrarilyJumpableGenerator.class
        };
        for (Class<?> type : types) {
            for (Method method : type.getDeclaredMethods()) {
                if (Modifier.isPublic(method.getModifiers())) {
                    MethodType signature = MethodType.methodType(method.getReturnType(), method.getParameterTypes());
                    System.out.println(type.getName() + " " + method.getName() + " " +
                            signature.toMethodDescriptorString());
                }
            }
        }
    }
}
