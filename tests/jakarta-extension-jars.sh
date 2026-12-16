# Sourced by the inventory and comparison scripts. Only the reference JVM
# and javac need these jars. The application contains no Jakarta API classes.
jakarta_api() {
    local path=$1
    if [[ -n ${JAVAWC_JAKARTA_API_DIR:-} && -f $JAVAWC_JAKARTA_API_DIR/${path##*/} ]]; then
        printf '%s/%s' "$JAVAWC_JAKARTA_API_DIR" "${path##*/}"
    else
        printf '%s/%s' "$repo" "$path"
    fi
}
extra+=("$(jakarta_api el/jakarta.el-api/6.0.1/jakarta.el-api-6.0.1.jar)")
extra+=("$(jakarta_api servlet/jsp/jakarta.servlet.jsp-api/4.0.0/jakarta.servlet.jsp-api-4.0.0.jar)")
extra+=("$(jakarta_api websocket/jakarta.websocket-api/2.2.0/jakarta.websocket-api-2.2.0.jar)")
extra+=("$(jakarta_api websocket/jakarta.websocket-client-api/2.2.0/jakarta.websocket-client-api-2.2.0.jar)")
extra+=("$(jakarta_api transaction/jakarta.transaction-api/2.0.1/jakarta.transaction-api-2.0.1.jar)")
extra+=("$(jakarta_api xml/bind/jakarta.xml.bind-api/4.0.5/jakarta.xml.bind-api-4.0.5.jar)")
extra+=("$(jakarta_api authentication/jakarta.authentication-api/3.1.0/jakarta.authentication-api-3.1.0.jar)")
extra+=("$(jakarta_api ws/rs/jakarta.ws.rs-api/4.0.0/jakarta.ws.rs-api-4.0.0.jar)")
