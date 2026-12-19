package example;

import jakarta.validation.Constraint;
import jakarta.validation.ConstraintValidator;
import jakarta.validation.ConstraintValidatorContext;
import jakarta.validation.Payload;
import jakarta.validation.Valid;
import jakarta.validation.executable.ValidateOnExecution;
import static jakarta.validation.executable.ExecutableType.*;
import jakarta.validation.constraints.*;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import jakarta.ws.rs.*;

@Path("/check")
@Produces("text/plain")
public class Validated extends ParentResource implements ChildContract, GenericContract<String> {
    @QueryParam("limit") @DefaultValue("1") @Min(1) public int limit;
    @GET @Path("limit")
    public String injectedLimit() { return Integer.toString(limit); }

    private static int calls;
    @GET
    public String query(@NotBlank @QueryParam("name") String name,
                        @Min(1) @Max(9) @QueryParam("page") @DefaultValue("1") long page,
                        @Size(min=2) @HeaderParam("X-Code") String code) {
        return ++calls+":"+name+":"+page;
    }

    @POST @Consumes("text/plain")
    public String body(@Size(min=3) String text) { return ++calls+":"+text; }

    @GET @Path("mapped")
    public String mapped(@QueryParam("q") String text) { calls++; return text; }

    @GET @Path("bad") @NotNull
    public String invalid() { calls++; return null; }

    @GET @Path("short") @Size(min=2)
    public String shortText() { calls++; return "x"; }

    @Target(ElementType.METHOD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=RangeCheck.class)
    public @interface Range {
        String message() default "range";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class RangeCheck implements ConstraintValidator<Range, Object[]> {
        public boolean isValid(Object[] values, ConstraintValidatorContext ctx) {
            return (int) values[0] <= (int) values[1];
        }
    }
    @GET @Path("range") @Range
    public String range(@QueryParam("from") int from, @QueryParam("to") int to) {
        return ++calls+":"+from+"-"+to;
    }
    public static class Filter {
        @NotBlank @QueryParam("term") public String term;
        @Min(1) @DefaultValue("1") @QueryParam("page") public int page;
    }
    @GET @Path("filter")
    public String filter(@Valid @BeanParam Filter filter) {
        return filter.term + ":" + filter.page;
    }

    public static class Key {
        @Size(min=2) String value;
        public Key(String value) { this.value = value; }
    }
    @GET @Path("key/{key}")
    public String key(@Valid @PathParam("key") Key key) { return ++calls+":"+key.value; }

    @Path("/broken")
    public static class Broken {
        @NotNull String missing;
        @GET public String read() { calls++; return "unreachable"; }
    }

    @Override @GET @Path("parent")
    public String parent(@QueryParam("q") String value) {return ++calls+":"+value;}

    @Override @GET @Path("interface")
    public String contract(@QueryParam("q") String value) {return ++calls+":"+value;}

    @Override public String fromGeneric(String value) { return "inherited:"+value; }

    @Override @GET @Path("generic")
    public String generic(@QueryParam("q") String value) {return ++calls+":"+value;}

    @Override @GET @Path("parent-return")
    public String inheritedReturn() {calls++;return "x";}

    @Path("/parent-broken")
    public static class ParentBroken extends MissingProperty {
        @GET public String read() { calls++; return "unreachable"; }
    }

    @Path("/execution") @Produces("text/plain")
    @ValidateOnExecution(type=NONE)
    public static class Execution {
        @GET @Path("class") @Size(min=4)
        public String skipped(@NotNull @QueryParam("q") String value) {return "ok";}

        @GET @Path("all") @ValidateOnExecution(type=ALL)
        public String all(@NotNull @QueryParam("q") String value) {return "ok";}

        @GET @Path("implicit") @ValidateOnExecution @Size(min=4)
        public String implicit() {return "ok";}

        @GET @Path("getter") @ValidateOnExecution(type=GETTER_METHODS)
        public String onlyGetters(@NotNull @QueryParam("q") String value) {return "ok";}

        @GET @Path("methods") @ValidateOnExecution(type={CONSTRUCTORS, NON_GETTER_METHODS})
        public String methods(@NotNull @QueryParam("q") String value) {return "ok";}
    }
    @Path("/enabled") @Produces("text/plain")
    @ValidateOnExecution(type=ALL)
    public static class Enabled {
        @GET @Path("default") @Size(min=4)
        public String checked() {return "ok";}

        @GET @Path("none") @ValidateOnExecution(type=NONE) @Size(min=4)
        public String unchecked(@NotNull @QueryParam("q") String value) {return "ok";}
    }

    @GET @Path("count")
    public String count() { return Integer.toString(calls); }
}

abstract class ParentResource {
    public abstract String parent(@NotBlank String value);
    @Size(min=3) public abstract String inheritedReturn();
}
interface Contract { String contract(@Size(min=2) String value); }
interface ChildContract extends Contract {}
interface GenericContract<T> {
    String generic(@NotNull T value);

    @GET @Path("generic-parent")
    String fromGeneric(@NotNull @QueryParam("q") T value);
}
class MissingProperty { @NotNull private String value; }
