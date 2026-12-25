#ifndef OPENPHOTOS_H
#define OPENPHOTOS_H

#include <stdint.h>

typedef struct {
    float x;
    float y;
    float w;
    float h;
} OpRect;

typedef struct {
    float width;
    float height;
    uint8_t fullscreen;
    uint8_t view;
    uint8_t editing;
    uint8_t controls;
    uint8_t video;
    uint8_t error;
    uint8_t strip;
    uint32_t catalog_len;
    uint8_t trim;
    uint8_t photo_edit;
    uint8_t cropping;
    uint8_t info;
    uint8_t compare;
    uint32_t tile;
} OpLayoutInput;

typedef struct {
    OpRect screen;
    OpRect top;
    OpRect stage;
    OpRect image;
    OpRect pinned;
    OpRect footer;
    OpRect strip;
    OpRect side;
    OpRect grid_area;
    uint32_t cols;
    float row;
    float cell;
    float total;
} OpLayout;

typedef struct {
    float zoom;
    uint8_t has_zoom;
    float pan_x;
    float pan_y;
    uint8_t turns;
} OpView;

OpLayout op_layout(OpLayoutInput input);
float op_view_scale(OpView view, OpRect area, uint32_t width, uint32_t height, float dpi);
OpRect op_view_bounds(OpView view, OpRect area, uint32_t width, uint32_t height, float dpi);
OpView op_view_zoom_at(OpView view, OpRect area, uint32_t width, uint32_t height, float dpi, float x, float y, float scale);
OpView op_view_drag(OpView view, OpRect area, OpRect image, float dx, float dy);
OpView op_view_rotate(OpView view, uint8_t clockwise);
OpView op_view_fit(OpView view);

#endif
