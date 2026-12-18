import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import java.util.*;

public class ValidationMixedGroupsProbe {
    interface First {}
    interface Second {}
    interface Unrelated {}
    @GroupSequence({First.class,Second.class}) interface Ordered {}
    @GroupSequence({Ordered.class,Unrelated.class}) interface All {}
    @NotNull(groups={First.class,Unrelated.class}) Object common;
    @NotNull(groups=First.class) Object start;
    @NotNull(groups=Second.class) Object finish;
    @NotNull(groups=Unrelated.class) Object separate;
    @NotNull Object basic;

    static void show(Validator v, ValidationMixedGroupsProbe f, Class<?>... groups) {
        List<String> paths = new ArrayList<>();
        for (ConstraintViolation<?> violation : v.validate(f,groups))
            paths.add(violation.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            Validator v=factory.getValidator();
            ValidationMixedGroupsProbe f = new ValidationMixedGroupsProbe();
            show(v,f,Ordered.class,Unrelated.class);
            show(v,f,Unrelated.class,Ordered.class,Ordered.class);
            show(v,f,Ordered.class,First.class);
            show(v,f,Ordered.class,Second.class);
            show(v,f,All.class,Ordered.class,Default.class);
            show(v,f,First.class,Unrelated.class);
            System.out.println(v.validate(f,First.class).equals(v.validate(f,First.class)));
            f.start=f.common="ok";
            show(v,f,All.class,Ordered.class,Default.class);
            show(v,f,Unrelated.class,Ordered.class);
            f.finish="ok";
            show(v,f,All.class,Ordered.class,Default.class);
        }
    }
}
