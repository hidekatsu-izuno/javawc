import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import jakarta.validation.groups.ConvertGroup;
import java.lang.annotation.*;
import java.lang.reflect.*;
import java.util.*;

public class ValidationConstraintProbe {
    interface Admin {}
    @GroupSequence({Default.class, Admin.class})
    interface Ordered {}
    interface Warning extends Payload {}

    @Valid @NotNull @NotNull(groups=Admin.class, message="custom", payload=Warning.class)
    @Size(min=2) @Pattern(regexp="[a-z]+", flags={Pattern.Flag.UNIX_LINES,Pattern.Flag.DOTALL})
    @Email
    @ConvertGroup(to=Admin.class)
    @ConvertGroup(from=Admin.class, to=Default.class)
    String name;

    @DecimalMin(value="2.5", inclusive=false) @Min(4) @Digits(integer=6, fraction=2)
    int count;

    static void describe(Class<?> type) {
        TreeMap<String,String> members = new TreeMap<>();
        for (Method m : type.getDeclaredMethods()) {
            Object value = m.getDefaultValue();
            members.put(m.getName(), m.getReturnType().getName() + "="
                + (value instanceof Object[] ? Arrays.toString((Object[])value) : String.valueOf(value)));
        }
        System.out.println(type.getName() + " " + members);
    }

    public static void main(String[] args) throws Exception {
        for (Class<?> type : new Class<?>[]{AssertFalse.class, AssertTrue.class, DecimalMax.class,
                DecimalMin.class, Digits.class, Email.class, Future.class, FutureOrPresent.class,
                Max.class, Min.class, Negative.class, NegativeOrZero.class, NotBlank.class, NotEmpty.class,
                NotNull.class, Null.class, Past.class, PastOrPresent.class, Pattern.class, Positive.class,
                PositiveOrZero.class, Size.class}) {
            Constraint constraint = type.getAnnotation(Constraint.class);
            System.out.println(constraint.validatedBy().length + " "
                + type.getAnnotation(Retention.class).value() + " "
                + Arrays.toString(type.getAnnotation(Target.class).value()));
            describe(type);
            describe(type.getAnnotation(Repeatable.class).value());
        }
        for (Pattern.Flag flag : Pattern.Flag.values()) {
            System.out.println(flag.name() + " " + Pattern.Flag.valueOf(flag.name()).getValue());
        }
        Field name = ValidationConstraintProbe.class.getDeclaredField("name");
        System.out.println(name.isAnnotationPresent(Valid.class) + " " + Default.class.isInterface());
        System.out.println(Arrays.toString(Ordered.class.getAnnotation(GroupSequence.class).value()));
        for (ConvertGroup mapping : name.getAnnotationsByType(ConvertGroup.class)) {
            System.out.println(mapping.from().getName() + " -> " + mapping.to().getName());
        }
        for (NotNull rule : name.getAnnotationsByType(NotNull.class)) {
            System.out.println(rule.message() + " " + Arrays.toString(rule.groups()) + " " + Arrays.toString(rule.payload()));
        }
        Size size = name.getAnnotation(Size.class);
        System.out.println(size.min() + " " + size.max());
        Pattern pattern = name.getAnnotation(Pattern.class);
        System.out.println(pattern.regexp() + " " + Arrays.toString(pattern.flags()));
        Email email = name.getAnnotation(Email.class);
        System.out.println(email.regexp() + " " + email.flags().length);
        Field count = ValidationConstraintProbe.class.getDeclaredField("count");
        DecimalMin minimum = count.getAnnotation(DecimalMin.class);
        Digits digits = count.getAnnotation(Digits.class);
        System.out.println(minimum.value() + " " + minimum.inclusive() + " " + count.getAnnotation(Min.class).value()
            + " " + digits.integer() + " " + digits.fraction());
    }
}
