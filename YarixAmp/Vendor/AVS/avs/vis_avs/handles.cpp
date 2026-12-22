#include "handles.h"

Handles h_instances;
Handles h_components;
Handles h_effects;
std::map<const Parameter*, std::vector<AVS_Parameter_Handle>> h_parameter_children;
