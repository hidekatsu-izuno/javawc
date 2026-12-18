import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.lang.annotation.ElementType;
import java.util.*;

public class ValidationTraversalProbe {
    public static class Child {
        @NotNull String value;
    }
    public static class Form {
        int reads;
        @Valid @NotNull Child child=new Child();
        @NotNull @Size(min=3) public String getCode(){reads++;return "x";}
    }
    static class Policy implements TraversableResolver {
        final String mode;
        final List<String> events=new ArrayList<>();
        Policy(String mode) { this.mode=mode; }
        String info(Object object,Path.Node node,Class<?> root,Path path,ElementType kind) {
            return (object==null?"-":object.getClass().getSimpleName())+":"+node.getName()+":"+node.getKind()+":"+root.getSimpleName()+":("+path+"):"+kind;
        }
        public boolean isReachable(Object object,Path.Node node,Class<?> root,Path path,ElementType kind) {
            events.add("read "+info(object,node,root,path,kind));
            if(mode.equals("error")) throw new IllegalArgumentException("test");
            return !mode.equals("deny");
        }
        public boolean isCascadable(Object object,Path.Node node,Class<?> root,Path path,ElementType kind) {
            events.add("cascade "+info(object,node,root,path,kind));
            if(mode.equals("cascadeError")) throw new IllegalStateException("test");
            return !mode.equals("skip");
        }
    }
    static void check(Validator v, Policy policy) {
        Form f=new Form();
        try {
            var paths=new ArrayList<String>();
            for(var violation:v.validate(f)) paths.add(violation.getPropertyPath().toString());
            Collections.sort(paths);
            System.out.println(paths+" reads="+f.reads);
            Collections.sort(policy.events);
            System.out.println(policy.events);
            policy.events.clear();
            System.out.println(v.validateProperty(f,"code").size()+" "+f.reads+" "+policy.events);
            policy.events.clear();
            System.out.println(v.validateValue(Form.class,"code","x").size()+" "+policy.events);
            policy.events.clear();
        } catch(ValidationException ex) {System.out.println(ex.getMessage()+" "+ex.getCause().getClass().getSimpleName());}
    }
    public static void main(String[] args) {
        var config=Validation.byDefaultProvider().configure();
        var policy=new Policy("deny");
        try(var f=config.traversableResolver(policy).buildValidatorFactory()){
            System.out.println(f.getTraversableResolver()==policy);
            var ctx=f.usingContext();
            for(String mode:new String[]{"allow","skip","error","cascadeError"}) {
                var local=new Policy(mode);
                check(ctx.traversableResolver(local).getValidator(),local);
            }
            check(ctx.traversableResolver(null).getValidator(),policy);
            check(f.getValidator(),policy);
        }
    }
}
